// Bug 0703: a call about one node the caller holds (`getElementName`, `createViolation`,
// `cyclomaticComplexity`, `linesOfCode`, `buildFingerprint`) sent the node's whole file with it,
// and the engine parsed and walked that file again, so a call cost what its file did. The file now
// crosses once per handle and version of its text, and the engine keeps what it reads of it.
import { describe, it, expect } from 'vitest'
import { Project, SyntaxKind } from 'ts-morph'
import type { Node, SourceFile } from 'ts-morph'
import { nativeHandle } from '@nielspeter/eess/internal'
import {
  buildFingerprint,
  createViolation,
  cyclomaticComplexity,
  getElementName,
  linesOfCode,
  resetProjectCache,
} from '../src/index.js'
import { nativeTsCall, nativeTsCallOn, nodeArg } from '../src/native-call.js'
import { sentDuring } from './support/sent-to-engine.js'

const FUNCTION = 'export function f(a: number) {\n  if (a && a > 1) return 1\n  return a ?? 2\n}\n'
/** A line the large file holds many times, and the small one never. */
const PADDING = 'const paddingOf0703 = [1, 2, 3].map((x) => x * 2)\n'

const calls: Array<[string, (n: Node) => unknown]> = [
  ['getElementName', (n) => getElementName(n)],
  ['createViolation', (n) => createViolation(n, 'm', { rule: 'r' })],
  ['cyclomaticComplexity', (n) => cyclomaticComplexity(n)],
  ['linesOfCode', (n) => linesOfCode(n)],
  ['buildFingerprint', (n) => buildFingerprint(n)],
]

function fileOf(text: string, path = '/src/a.ts'): SourceFile {
  return new Project({ useInMemoryFileSystem: true }).createSourceFile(path, text)
}

function firstFunction(sf: SourceFile): Node {
  const f = sf.getFunctions()[0]
  if (f === undefined) throw new Error(`no function in ${sf.getFilePath()}`)
  return f
}

/** The characters a run hands the engine: each request with the texts handed beside it. */
function charactersSent(run: () => unknown): number {
  return sentDuring(run).reduce((n, r) => n + r.length, 0)
}

/** How many times `part` occurs in what a run hands the engine. */
function timesSent(run: () => unknown, part: string): number {
  return sentDuring(run).reduce((n, r) => n + r.split(part).length - 1, 0)
}

/** `.clear()` of the handle the next request goes to: what it keeps is dropped, the handle kept. */
function clearHandle(): void {
  const handle = nativeHandle()
  const clear: unknown = Reflect.get(handle, 'clear')
  if (typeof clear !== 'function') throw new Error('the handle has no clear()')
  Reflect.apply(clear, handle, [])
}

describe('a call about a node the caller holds (bug 0703)', () => {
  it.each(calls)(
    '%s sends as many characters for a node in a large file as in a small one',
    (_, call) => {
      const small = firstFunction(fileOf(FUNCTION, '/src/s.ts'))
      const large = firstFunction(fileOf(FUNCTION + PADDING.repeat(4_000), '/src/l.ts'))
      call(small)
      call(large)
      const [s, l] = [charactersSent(() => call(small)), charactersSent(() => call(large))]
      expect(l - s).toBeLessThan(20)
      expect(l).toBeLessThan(2_000)
    },
  )

  it.each(calls)('%s sends a file once, and names it after', (_, call) => {
    const sf = fileOf(FUNCTION + PADDING)
    const f = firstFunction(sf)
    expect(timesSent(() => call(f), 'paddingOf0703')).toBe(1)
    expect(timesSent(() => call(f), 'paddingOf0703')).toBe(0)
    expect(timesSent(() => call(sf), 'paddingOf0703')).toBe(0)
  })

  it('answers a file edited in memory on its new text, sent again', () => {
    const sf = fileOf(FUNCTION)
    expect(getElementName(firstFunction(sf))).toBe('f')
    expect(linesOfCode(firstFunction(sf))).toBe(4)
    sf.getFunctionOrThrow('f').rename('renamedOf0703')
    sf.getFunctionOrThrow('renamedOf0703').insertStatements(0, 'const b = 1\nconst c = 2')
    let name: unknown
    expect(
      timesSent(() => (name = getElementName(firstFunction(sf))), 'renamedOf0703'),
    ).toBeGreaterThan(0)
    expect(name).toBe('renamedOf0703')
    expect(linesOfCode(firstFunction(sf))).toBe(6)
    expect(cyclomaticComplexity(firstFunction(sf))).toBe(4)
  })

  it('sends a file again to a handle that no longer keeps it, and answers as before', () => {
    const sf = fileOf(FUNCTION + PADDING)
    const f = firstFunction(sf)
    const before = calls.map(([, call]) => call(f))
    clearHandle()
    let after: unknown[] = []
    const sent = sentDuring(() => (after = calls.map(([, call]) => call(f))))
    expect(after).toEqual(before)
    // The first call is told the file is missing and sends it again; the others name it.
    expect(sent.filter((r) => r.includes('paddingOf0703'))).toHaveLength(1)
    expect(sent).toHaveLength(calls.length + 1)
  })

  it('sends a file again to the handle made after the last was dropped', () => {
    const sf = fileOf(FUNCTION + PADDING)
    const f = firstFunction(sf)
    const before = calls.map(([, call]) => call(f))
    resetProjectCache()
    let after: unknown[] = []
    expect(timesSent(() => (after = calls.map(([, call]) => call(f))), 'paddingOf0703')).toBe(1)
    expect(after).toEqual(before)
  })

  it('answers each node as the file sent with every call does, wide characters and all', () => {
    // Offsets in UTF-16 units: characters of two and three bytes, and pairs of surrogates.
    const wide = [
      'const é = "😀 a"; /* ünïcode 🎉 */',
      'export class Ç { m(x: string) { return x ?? "€" } get g() { return 1 } }',
      'export const h = (s: string) => s.length > 2 ? "ok 👍" : `t ${s} 🙂`',
      'function k() { for (const c of "ab") { if (c) { try { k() } catch { /* 💥 */ } } } }',
      'export default { a: () => 1, b() { return 2 }, c: function named() { return 3 } }',
    ].join('\n')
    const sf = fileOf(`${wide}\n${FUNCTION}`)
    const kinds = new Set([
      'SourceFile',
      'VariableStatement',
      'ClassDeclaration',
      'MethodDeclaration',
      'GetAccessor',
      'ArrowFunction',
      'FunctionExpression',
      'FunctionDeclaration',
      'Block',
      'IfStatement',
      'ConditionalExpression',
      'BinaryExpression',
      'CallExpression',
      'Identifier',
      'StringLiteral',
      'TemplateExpression',
      'ObjectLiteralExpression',
      'PropertyAssignment',
      'CatchClause',
    ])
    const nodes = [sf, ...sf.getDescendants()].filter((n) => kinds.has(n.getKindName()))
    expect(nodes.length).toBeGreaterThan(60)
    const asked = (ask: () => unknown): unknown => {
      try {
        return ask()
      } catch (error) {
        return `threw ${error instanceof Error ? error.message : String(error)}`
      }
    }
    for (const fn of [
      'getElementName',
      'cyclomaticComplexity',
      'linesOfCode',
      'buildFingerprint',
    ]) {
      for (const n of nodes) {
        const each = asked(() => nativeTsCall(fn, [nodeArg(n)]))
        expect(
          asked(() => nativeTsCallOn(fn, n)),
          `${fn} ${n.getKindName()} ${n.getStart()}`,
        ).toEqual(each)
      }
    }
    for (const n of nodes) {
      const line = n.getStartLineNumber()
      expect(nativeTsCallOn('createViolation', n, [line])).toEqual(
        nativeTsCall('createViolation', [nodeArg(n), line]),
      )
    }
    expect(nodes.some((n) => n.getKind() === SyntaxKind.ArrowFunction)).toBe(true)
  })
})
