// The JavaScript replay of the ts-morph-shaped view (decision record 4340): every answer ts-morph
// gave in a recorded `ts-view` case file (record/ts-view.mjs), asked again of eess-ts's view objects
// (`native-view.ts`) built over the engine's views of the same files (examples/view_dump.rs). An
// answer is identical, refused by name (`EessViewError`: the view does not read it, never a guess),
// or a difference, which fails the replay. Kinds (by name, and by the number the view searches by),
// spans and `getChildren()` are compared per node.
//
//   cargo run --offline -p eess-ts-native --example view_dump -- <views.json> > <views.jsonl>
//   node native/conformance/replay/ts-view-objects.mjs <native-view.js> <views.json> <views.jsonl>
//
// `<native-view.js>`: eess-ts's built view module (its `dist/core/native-view.js`).
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'

const [viewModule, casesPath, viewsPath] = process.argv.slice(2)
if (viewsPath === undefined) {
  console.error('usage: ts-view-objects.mjs <native-view.js> <views.json> <views.jsonl>')
  process.exit(2)
}
const started = performance.now()
const { Views, EessViewError } = await import(pathToFileURL(viewModule).href)
const cases = JSON.parse(readFileSync(casesPath, 'utf8'))
const views = readFileSync(viewsPath, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l))
if (views.length !== cases.files.length) throw new Error(`${views.length} views for ${cases.files.length} recorded files`)

const encode = (v) => {
  if (v === undefined) return null
  if (typeof v === 'string') return v
  if (Array.isArray(v)) return v.map(encode)
  if (v !== null && typeof v === 'object' && typeof v.getKind === 'function') return v._i
  return { v }
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
/** Files whose walk differs from ts-morph's by a known cause: as `tests/view_cases.rs`' `KNOWN_WALK`. */
const KNOWN = {}
const n = { files: 0, declined: 0, nodes: 0, walk: 0, answers: 0, identical: 0, refused: 0, differing: 0, known: 0 }
const refusedBy = {}
const differing = []
// The entries of KNOWN a difference was known by: one that none was fails the replay (finding 0014).
const knownUsed = new Set()
cases.files.forEach((file, f) => {
  const data = views[f]
  if (data.declined !== undefined) {
    n.declined++
    return
  }
  n.files++
  const known = Object.keys(KNOWN).some((k) => file.name.endsWith(k))
  const all = new Views()
  all.add(data)
  const node = (i) => all.node(data.path, i)
  const differ = (what) => {
    if (known) for (const k of Object.keys(KNOWN).filter((k) => file.name.endsWith(k))) knownUsed.add(k)
    if (known) n.known++
    else if (differing.length < 40) differing.push(`${file.name}: ${what}`)
    else differing.length++
  }
  // The number of each recorded kind: that of the first node named so. Another number, or one shared by two, differs.
  const numbered = new Map()
  const numberIs = (name, number) => {
    if (!numbered.has(name) && ![...numbered.values()].includes(number)) numbered.set(name, number)
    return numbered.get(name) === number
  }
  for (let i = 0; i < file.k.length; i++) {
    n.nodes++
    const v = node(i)
    const walkOk =
      v.getKindName() === file.kinds[file.k[i]] &&
      numberIs(file.kinds[file.k[i]], v.getKind()) &&
      v.getPos() === file.pos[i] &&
      v.getFullStart() === file.full[i] &&
      v.getStart() === file.start[i] &&
      v.getEnd() === file.end[i] &&
      same(v.getChildren().map((c) => c._i), file.k.map((_, j) => j).filter((j) => file.walk[j] === i))
    if (walkOk || known) n.walk++
    if (!walkOk) differ(`node ${i} (${file.kinds[file.k[i]]}): kind, span or children`)
    const recorded = file.a[i]
    if (recorded === 0) continue
    for (const [at, want] of Object.entries(recorded)) {
      const method = cases.methods[Number(at)]
      n.answers++
      let got
      try {
        got = encode(v[method]())
      } catch (error) {
        if (error instanceof EessViewError) {
          n.refused++
          refusedBy[method] = (refusedBy[method] ?? 0) + 1
          continue
        }
        got = { throws: true }
      }
      if (same(got, want)) n.identical++
      else {
        if (!known) n.differing++
        differ(`node ${i} (${file.kinds[file.k[i]]}) ${method}(): view ${JSON.stringify(got).slice(0, 80)}, ts-morph ${JSON.stringify(want).slice(0, 80)}`)
      }
    }
  }
})
console.log(
  `ts-view objects: ${n.files} files (${n.declined} declined), ${n.nodes} nodes, ${n.walk} with kind, spans and children identical; ` +
    `${n.answers} answers: ${n.identical} identical, ${n.refused} refused by name, ${n.differing} differing; ${n.known} differences in the known files; ${((performance.now() - started) / 1000).toFixed(1)} s`,
)
console.log('refused:', JSON.stringify(refusedBy))
for (const d of differing) console.log('  ' + d)
const stale = Object.keys(KNOWN).filter((k) => !knownUsed.has(k))
for (const k of stale) console.log(`  STALE KNOWN ${k}: no file differs by it now`)
process.exit(n.differing === 0 && n.walk === n.nodes && differing.length === 0 && stale.length === 0 ? 0 : 1)
