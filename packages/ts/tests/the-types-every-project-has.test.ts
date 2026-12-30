import { expect, it } from 'vitest'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { nativeAskRead } from '@nielspeter/eess/internal'
import { EESS_TS } from '../src/native-asker.js'
import { Project, type Node } from 'ts-morph'

/**
 * Bug 1134: every declaration file of the packages nearly every project has, as the engine views it and as
 * ts-morph reads it, node by node: kind, positions and parent. One file eess does not read refuses each rule
 * whose own function reaches it, and one it reads otherwise answers that function wrongly, in silence.
 *
 * What is installed here is TypeScript and `@types/node`. `EESS_TYPES_ROOT` names another `node_modules`,
 * for those of the packages below that it holds: run by hand over all five.
 */
const ROOT = resolve(
  process.env['EESS_TYPES_ROOT'] ?? join(import.meta.dirname, '../../../node_modules'),
)
const PACKAGES = ['typescript/lib', '@types/node', '@types/react', '@types/react-dom', 'next']

/** The files the engine refuses, and by what: this list only shrinks (bug 1140). */
const REFUSED: Record<string, string> = {
  'typescript/lib/lib.dom.d.ts': "a JSDoc @import whose clause is no import's",
}

/** A node as both sides say it: its depth in the walk, its kind, its position, start and end. */
type Said = string

function theirs(path: string, text: string): Said[] {
  const said: Said[] = []
  const visit = (node: Node, depth: number): void => {
    said.push(
      `${String(depth)} ${node.getKindName()} ${String(node.getPos())} ${String(node.getStart())} ${String(node.getEnd())}`,
    )
    for (const child of node.getChildren()) visit(child, depth + 1)
  }
  visit(new Project({ useInMemoryFileSystem: true }).createSourceFile(path, text), 0)
  return said
}

const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : [])
const numbers = (v: unknown): number[] => list(v).map(Number)

/** The engine's view of `path`, or the reason it gives none. */
function ours(path: string): Said[] | string {
  const answer = nativeAskRead(EESS_TS, "a file's view", {
    op: 'rule',
    id: '(view)',
    plan: {},
    fileView: path,
  })
  if (answer['judged'] !== true) return String(answer['reason'])
  const view: unknown = list(answer['files'])[0]
  const of = (key: string): unknown =>
    typeof view === 'object' && view !== null ? Reflect.get(view, key) : undefined
  const kinds = list(of('kinds')).map(String)
  const [pos, start, end, walk] = ['pos', 'start', 'end', 'walk'].map((key) => numbers(of(key)))
  const depth: number[] = []
  return numbers(of('k')).map((k, i) => {
    const kind = kinds[k] ?? ''
    const parent = walk?.[i] ?? -1
    depth.push(parent < 0 ? 0 : (depth[parent] ?? 0) + 1)
    // ts-morph's `getPos()` of a comment node is its start; the view sends its full start.
    const at = kind.endsWith('CommentTrivia') ? start?.[i] : pos?.[i]
    return `${String(depth[i])} ${kind} ${String(at)} ${String(start?.[i])} ${String(end?.[i])}`
  })
}

const files = PACKAGES.filter((name) => existsSync(join(ROOT, name))).flatMap((name) =>
  readdirSync(join(ROOT, name), { recursive: true, encoding: 'utf8' })
    .filter((file) => file.endsWith('.d.ts') && !file.includes('node_modules'))
    .map((file) => join(ROOT, name, file)),
)

it('is asked over the types that are installed', () => {
  expect(files.some((file) => file.endsWith('/typescript/lib/typescript.d.ts'))).toBe(true)
  expect(files.some((file) => file.endsWith('/@types/node/fs.d.ts'))).toBe(true)
})

it('views each file as ts-morph reads it, but for those listed', () => {
  const refused: Record<string, string> = {}
  const differing: string[] = []
  let nodes = 0
  for (const file of files) {
    const name = relative(ROOT, file)
    const view = ours(file)
    if (typeof view === 'string') {
      refused[name] = view
      continue
    }
    const read = theirs('/f.d.ts', readFileSync(file, 'utf8'))
    nodes += read.length
    const at = read.findIndex((said, i) => said !== view[i])
    if (at >= 0 || read.length !== view.length)
      differing.push(`${name}: ts-morph ${read[at] ?? '(ends)'}, the view ${view[at] ?? '(ends)'}`)
  }
  expect(differing).toEqual([])
  expect(refused).toEqual(REFUSED)
  expect(nodes).toBeGreaterThan(100_000)
  if (process.env['EESS_TYPES_ROOT'] !== undefined)
    console.warn(`${String(files.length)} files of ${ROOT}, ${String(nodes)} nodes compared`)
}, 120_000)
