// The JavaScript replay of the native view's type-checker reads (decision 4344): every answer
// ts-morph's checker gave in a recorded `ts-view` types case file (record/ts-view.mjs --types),
// asked again of eess-ts's view objects (`native-view.ts`) over the engine's views of the same files
// (examples/view_dump.rs), their `getType()`, `getSymbol()`, `getBaseClass()` and `getReturnType()`
// answered by the TypeScript checker the host builds for the project's tsconfig
// (`native-checker.ts`). An answer is identical, refused by name (`EessViewError`), or a difference,
// which fails the replay.
//
//   cargo run --offline -p eess-ts-native --example view_dump -- <types.json> > <views.jsonl>
//   node native/conformance/replay/ts-view-types.mjs <native-view.js> <types.json> <views.jsonl> <typescript>
//   node native/conformance/replay/ts-view-types.mjs <native-view.js> <out.json> <views.jsonl> - <tsconfig>
//
// The second form replays a recording of a project kept outside the repository
// (`record/ts-view.mjs --types --out <out.json> <tsconfig>`) against that project where it lies.
//
// `<typescript>`: the `typescript` package the project resolves (its folder), as an adopter's
// project resolves its own. The recorded project is written to a scratch folder under
// `.harness-data/` and removed after.
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { scratch } from '../eess-root.mjs'
import { symbolSummary, typeAnswers, typeSummary } from '../record/ts-types-summary.mjs'

const [viewModule, casesPath, viewsPath, typescript, external] = process.argv.slice(2)
if (typescript === undefined) {
  console.error('usage: ts-view-types.mjs <native-view.js> <types.json> <views.jsonl> <typescript>')
  process.exit(2)
}
const started = performance.now()
const { Views } = await import(pathToFileURL(viewModule).href)
// The views reach TypeScript's checker only through the checker module, which registers itself when
// it loads (`registerCheckers`; `native-view.ts` imports it as a type only): loaded here as the
// package's entries load it, from beside the view module (finding 5962).
await import(pathToFileURL(join(dirname(resolve(viewModule)), 'native-checker.js')).href)
const cases = JSON.parse(readFileSync(casesPath, 'utf8'))
if (cases.tsconfig === null && external === undefined) throw new Error('a types case file recorded outside the repository: name its tsconfig')
const views = readFileSync(viewsPath, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l))
if (views.length !== cases.files.length) throw new Error(`${views.length} views for ${cases.files.length} recorded files`)

const root = external === undefined ? mkdtempSync(join(scratch(), 'ts-view-types-replay-')) : resolve(external, '..')
const n = { files: 0, declined: 0, walkDiffers: 0, nodes: 0, answers: 0, identical: 0, refused: 0, differing: 0, inDeclined: 0, symbolIds: 0 }
/** The files whose view the engine declined (by a named reason): not replayed, nor answers naming them. */
const declined = new Set()
/**
 * A unique symbol's property is named `__@<name>@<id>` by TypeScript, the id its symbol counter's
 * (the order the checker made symbols in, which no two programs share): blanked, such an answer is
 * counted apart (finding 4482), never as identical.
 */
const counterless = (v) => JSON.stringify(v).replace(/__@([^@"]+)@\d+/g, '__@$1@<id>')
const names = (v) => (Array.isArray(v) ? (v.length === 2 && v.every(Number.isInteger) ? declined.has(v[0]) : v.some(names)) : v !== null && typeof v === 'object' ? Object.values(v).some(names) : false)
const refusedBy = {}
const differing = []
try {
  if (external === undefined) {
    writeFileSync(join(root, 'tsconfig.json'), cases.tsconfig)
    mkdirSync(join(root, 'node_modules'))
    symlinkSync(resolve(typescript), join(root, 'node_modules', 'typescript'))
  }
  const all = new Views()
  const paths = cases.files.map((f) => join(root, f.name))
  cases.files.forEach((file, f) => {
    if (external === undefined) {
      mkdirSync(resolve(paths[f], '..'), { recursive: true })
      writeFileSync(paths[f], file.text)
    }
    if (views[f].declined !== undefined) {
      declined.add(f)
      n.declined++
      return
    }
    all.add({ ...views[f], path: paths[f] })
  })
  all.project = { tsconfig: external === undefined ? join(root, 'tsconfig.json') : resolve(external) }
  const norm = (text) => text.split(root).join('<root>')
  const place = (v) => {
    const f = paths.indexOf(v._file.data.path)
    return f < 0 ? null : [f, v._i]
  }
  const summary = { type: (t) => typeSummary(t, norm), symbol: (s) => symbolSummary(s, place, norm) }
  // A file whose walk differs from ts-morph's (finding 4343: a JSDoc on the end-of-file token) is
  // left out as a declined one is, by that reason.
  const walks = cases.files.map((file, f) => {
    if (declined.has(f)) return []
    const nodes = file.kinds.map((_, i) => all.node(paths[f], i))
    const data = views[f]
    if (data.k.length !== file.kinds.length || nodes.some((v, i) => v.getKindName() !== file.kinds[i])) {
      console.log(`  walk differs, left out: ${file.name} (${data.k.length} nodes in the view, ${file.kinds.length} in ts-morph)`)
      declined.add(f)
      n.walkDiffers++
      return []
    }
    n.files++
    return nodes
  })
  // Each node is asked what ts-morph was asked of it.
  const got = typeAnswers(walks, place, summary, (f, i) => (cases.files[f].a[i] === 0 ? null : Object.keys(cases.files[f].a[i])))
  for (const f of declined) cases.files[f].a = []
  all.wanted.clear()
  cases.files.forEach((file, f) => {
    file.a.forEach((want, i) => {
      if (want === 0) return
      n.nodes++
      for (const [key, recorded] of Object.entries(want)) {
        n.answers++
        const answer = got[f][i][key]
        if (answer?.refused !== undefined) {
          n.refused++
          const why = answer.refused.replace(/^.*?: /, '').slice(0, 80)
          refusedBy[why] = (refusedBy[why] ?? 0) + 1
          continue
        }
        if (JSON.stringify(answer) === JSON.stringify(recorded)) n.identical++
        else if (names(recorded)) n.inDeclined++
        else if (counterless(answer) === counterless(recorded)) n.symbolIds++
        else {
          n.differing++
          if (differing.length < 40) differing.push(`${file.name} node ${i} (${file.kinds[i]}) ${key}: view ${JSON.stringify(answer).slice(0, 300)}\n      ts-morph ${JSON.stringify(recorded).slice(0, 300)}`)
        }
      }
    })
    all.release()
  })
} finally {
  if (external === undefined) rmSync(root, { recursive: true, force: true })
}
console.log(
  `ts-view types: ${n.files} files (${n.declined} declined, ${n.walkDiffers} with another walk), ${n.nodes} nodes; ${n.answers} answers: ${n.identical} identical, ${n.refused} refused by name, ${n.differing} differing, ${n.inDeclined} naming a declined file, ${n.symbolIds} identical but for a unique symbol's counter; ` +
    `typescript ${cases.typescript} recorded; ${((performance.now() - started) / 1000).toFixed(1)} s`,
)
if (Object.keys(refusedBy).length > 0) console.log('refused:', JSON.stringify(refusedBy))
for (const d of differing) console.log('  ' + d)
// A refusal because a module was not loaded is the replay's own fault, not the view's: it fails.
const unloaded = Object.entries(refusedBy).filter(([why]) => /not loaded/.test(why))
for (const [why, count] of unloaded) console.log(`  the replay loaded too little: ${count} answers refused, ${why}`)
process.exit(n.differing === 0 && unloaded.length === 0 ? 0 : 1)
