// The recorder of the `ts-view` cases (decision record 4340): each source file as ts-morph answers
// it, node by node in the order of a `getChildren()` walk: its kind, `getPos()`, `getFullStart()`
// (`full`: a comment node's differs from its `getPos()`), `getStart()`, `getEnd()`, the node whose
// `getChildren()` holds it (`walk`), and what each accessor of `METHODS` answers (`a`, by the
// accessor's index; a node by its place in the walk). The oracle is the ts-morph of stock eess 8595143 (`EESS_ROOT`, eess-root.mjs),
// never the engine. Replayed by `crates/eess-ts-native/tests/view_cases.rs` and
// `replay/ts-view-objects.mjs`.
//
//   node native/conformance/record/ts-view.mjs --out <cases.json> <file or folder>...
//   node native/conformance/record/ts-view.mjs --again <cases.json>
//
// `--out` records the source files given (a folder's `.ts` and `.tsx`, by name) under their path from
// the folder given. `--again` asks ts-morph each text a case file holds once more and fails where an
// answer differs: the proof that this recorder is the one the file was made by.
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { basename, join, relative } from 'node:path'
import { EESS_ROOT, eessPin } from '../eess-root.mjs'

const { Project, ts } = createRequire(join(EESS_ROOT, 'packages/ts/package.json'))('ts-morph')

const METHODS = [
  'getExpression', 'getArguments', 'getTypeArguments', 'getArgumentExpression', 'getNameNode', 'getName',
  'getInitializer', 'getTypeNode', 'getProperties', 'getElements', 'getParameters', 'getBody', 'getLeft',
  'getRight', 'getOperatorToken', 'getHead', 'getTemplateSpans', 'getLiteral', 'getStatements', 'getMembers',
  'getModuleSpecifier', 'getModuleSpecifierValue', 'getLiteralText', 'getLiteralValue', 'getMethods',
  'getConstructors', 'getHeritageClauses', 'getExtends', 'getClasses', 'getFunctions', 'getImportDeclarations',
  'getTryBlock', 'getCatchClause', 'getFinallyBlock', 'getVariableDeclaration', 'getBlock', 'getThenStatement',
  'getElseStatement', 'getImportClause', 'getDecorators', 'getModifiers', 'getCaseBlock', 'getClauses',
  'getCondition', 'getWhenTrue', 'getWhenFalse', 'getOperand', 'getDeclarationList', 'getDeclarations',
  'getStatement', 'getIncrementor', 'getTag', 'getTemplate', 'getLabel', 'getOpeningElement', 'getClosingElement',
  'getJsxChildren', 'getTagNameNode', 'getAttributes', 'getNamedImports', 'getNamedExports', 'getDefaultImport',
  'getNamespaceImport', 'getNamespaceExport', 'getAliasNode', 'isTypeOnly',
]

/** One source as ts-morph answers it. */
function view(name, text) {
  const project = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: { target: ts.ScriptTarget.ESNext, jsx: ts.JsxEmit.Preserve },
  })
  const extension = ['.d.ts', '.tsx'].find((e) => name.endsWith(e)) ?? '.ts'
  const file = project.createSourceFile(`/f${extension}`, text)
  const nodes = []
  const at = new Map()
  const walk = []
  const visit = (node, parent) => {
    at.set(node, nodes.length)
    nodes.push(node)
    walk.push(parent)
    const here = nodes.length - 1
    for (const child of node.getChildren()) visit(child, here)
  }
  visit(file, -1)
  let outside = 0
  const encode = (v) => {
    if (v === undefined) return null
    if (typeof v === 'string') return v
    if (Array.isArray(v)) return v.map(encode)
    if (v !== null && typeof v === 'object' && typeof v.getKind === 'function') {
      const i = at.get(v)
      if (i === undefined) outside++
      return i ?? null
    }
    return { v: typeof v === 'bigint' ? String(v) : v }
  }
  const kinds = []
  const k = nodes.map((node) => {
    const kind = node.getKindName()
    if (!kinds.includes(kind)) kinds.push(kind)
    return kinds.indexOf(kind)
  })
  const a = nodes.map((node) => {
    const answers = {}
    METHODS.forEach((method, m) => {
      if (typeof node[method] !== 'function') return
      try {
        answers[m] = encode(node[method]())
      } catch {
        answers[m] = { throws: true }
      }
    })
    return Object.keys(answers).length === 0 ? 0 : answers
  })
  return {
    name,
    text,
    kinds,
    k,
    pos: nodes.map((node) => node.getPos()),
    full: nodes.map((node) => node.getFullStart()),
    start: nodes.map((node) => node.getStart()),
    end: nodes.map((node) => node.getEnd()),
    walk,
    a,
    outside,
  }
}

/** The source files `given` names, each with the name it is recorded under. */
function sources(given) {
  if (!statSync(given).isDirectory()) return [[basename(given), given]]
  return readdirSync(given, { recursive: true, encoding: 'utf8' })
    .filter((f) => /\.tsx?$/.test(f))
    .sort()
    .map((f) => [relative(given, join(given, f)), join(given, f)])
}

const [how, file, ...given] = process.argv.slice(2)
if (file === undefined || !['--out', '--again'].includes(how) || (how === '--out') !== given.length > 0) {
  console.error('usage: ts-view.mjs --out <cases.json> <file or folder>... | --again <cases.json>')
  process.exit(2)
}
if (how === '--again') {
  const recorded = JSON.parse(readFileSync(file, 'utf8'))
  let differing = 0
  for (const was of recorded.files) {
    const now = view(was.name, was.text)
    for (const key of Object.keys(was)) {
      if (JSON.stringify(was[key]) === JSON.stringify(now[key])) continue
      differing++
      console.log(`${was.name}: ${key} differs`)
      break
    }
  }
  console.log(`ts-view: ${recorded.files.length} recorded files asked again of ts-morph, ${differing} differ`)
  process.exit(differing === 0 ? 0 : 1)
}
const { commit, clean } = eessPin()
const files = given.flatMap(sources).map(([name, path]) => view(name, readFileSync(path, 'utf8')))
const counts = Object.fromEntries(
  METHODS.map((method, m) => [method, files.reduce((n, f) => n + f.a.filter((x) => x !== 0 && m in x).length, 0)]),
)
writeFileSync(
  file,
  `${JSON.stringify({ schema: 'eess-ts-view/1', eess: { commit, clean }, recorder: 'native/conformance/record/ts-view.mjs', methods: METHODS, counts, files })}\n`,
)
console.log(`ts-view: ${files.length} files recorded in ${file}, ${files.reduce((n, f) => n + f.k.length, 0)} nodes`)
