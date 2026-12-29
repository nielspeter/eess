// Whole files, each as the program reads it, by its own extension: ts-morph's walk against the engine's
// view, node by node (each node's kind, `getPos()`, `getStart()`, `getEnd()` and the node whose
// `getChildren()` holds it). A run by hand beside `ts-comments.mjs`, which asks each comment alone, in a
// file of its own: what depends on where a comment stands is seen only here (bug 1150, the comment before
// a directive, had been wrong in 414 installed files). It is no job of CI's, since what is installed
// differs from day to day. The oracle is the ts-morph of stock eess 8595143 (`EESS_ROOT`, eess-root.mjs).
//
//   node native/conformance/replay/ts-files.mjs <engine> <file or folder>...
//
// `<engine>`: a built library (`eess-binding.<platform>.node`). Of a folder, each `.js`, `.ts` and their
// kin under 2 MB. A file the engine refuses is counted by its reason, one that differs named with the
// first node that does; any that differs fails the run, and so does a run that compared none.
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { extname, join, resolve } from 'node:path'
import { EESS_ROOT } from '../eess-root.mjs'

const [engine, ...given] = process.argv.slice(2)
if (given.length === 0) {
  console.error('usage: ts-files.mjs <engine> <file or folder>...')
  process.exit(2)
}
const { Engine } = createRequire(import.meta.url)(resolve(engine))
const { Project, ts } = createRequire(join(EESS_ROOT, 'packages/ts/package.json'))('ts-morph')

const files = []
const collect = (path) => {
  if (statSync(path).isDirectory()) for (const name of readdirSync(path).sort()) collect(join(path, name))
  else if (given.includes(path) || (/\.[cm]?[jt]sx?$/.test(path) && statSync(path).size < 2e6)) files.push(path)
}
given.forEach(collect)

const handle = new Engine()
/** The engine's view of `text` as the file `path`, or why there is none. */
const viewOf = (path, text) => {
  const said = JSON.parse(
    handle.judge(
      JSON.stringify({
        version: 'eess-plan/1', dialect: 'eess-ts', cwd: '/', env: {}, op: 'rule', id: '(view)', plan: {},
        fileView: path, texts: { [path]: text },
      }),
    ),
  )
  const line = said.stdout === undefined ? { reason: said.detail } : JSON.parse(said.stdout)
  return line.judged === true ? { view: line.files[0] } : { reason: String(line.reason).split('\n')[0] }
}
const nodesOfView = (v) => {
  const kinds = v.exactKinds ?? v.kinds // `kinds` names one for an older host (bug 1170)
  return v.k.map((k, i) => {
    // A comment node's `getPos()` is where it starts; the view holds its full start.
    const pos = kinds[k].endsWith('CommentTrivia') ? v.start[i] : v.pos[i]
    return `${kinds[k]} ${pos} ${v.start[i]}-${v.end[i]} in ${v.walk[i]}`
  })
}
const nodesOfTsMorph = (path, text) => {
  const project = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: { target: ts.ScriptTarget.ESNext, jsx: ts.JsxEmit.Preserve, allowJs: true },
  })
  const nodes = []
  const visit = (node, held) => {
    const at = nodes.push(`${node.getKindName()} ${node.getPos()} ${node.getStart()}-${node.getEnd()} in ${held}`) - 1
    for (const child of node.getChildren()) visit(child, at)
  }
  visit(project.createSourceFile(path, text), -1)
  return nodes
}

const refused = new Map()
const differing = []
let [same, nodes] = [0, 0]
for (const file of files) {
  const text = readFileSync(file, 'utf8').replace(/^\ufeff/, '')
  const path = `/f${/\.d\.[cm]?ts$/.exec(file)?.[0] ?? extname(file)}`
  const { view, reason } = viewOf(path, text)
  if (view === undefined) {
    const why = reason.replaceAll(path, 'the file')
    refused.set(why, [...(refused.get(why) ?? []), file])
    continue
  }
  const [mine, its] = [nodesOfView(view), nodesOfTsMorph(path, text)]
  nodes += its.length
  const at = its.findIndex((n, i) => n !== mine[i])
  if (at < 0 && mine.length === its.length) same++
  else differing.push(`${file}: node ${at} of ${its.length} (the view: ${mine.length}): ts-morph ${its[at]}, the view ${mine[at]}`)
}
const held = [...refused.values()].reduce((n, list) => n + list.length, 0)
console.log(`ts-files: ${files.length} files: ${same} the same (${nodes} nodes compared), ${differing.length} differing, ${held} refused`)
for (const line of differing) console.log(`  ${line}`)
for (const [why, list] of [...refused].sort((a, b) => b[1].length - a[1].length)) console.log(`  refused ${list.length}: ${why} (${list[0]})`)
if (differing.length > 0 || same === 0) process.exit(1)
