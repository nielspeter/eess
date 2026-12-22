import { describe, it, expect, beforeAll, afterAll } from 'vitest'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import util from 'node:util'
import ts from 'typescript'
import * as tsMorph from 'ts-morph'
import { Node, Project } from 'ts-morph'
import { functions, haveNameMatching, project, type ArchFunction } from '../../src/index.js'
import { EessViewError, isNativeView, NodeView, refusals } from '../../src/native-view.js'
import { callMethod } from '../../src/native-read.js'
import { isNode } from '../../src/node-kinds.js'
import { SymbolView, TypeView } from '../../src/native-checker.js'

/**
 * Bug 0743, ADR-025 clause 6: what the native view answers for every public member ts-morph declares of
 * every kind of object the view hands out, read from the declarations of ts-morph 27 and 28 (the peer
 * range) and of the installed one (in CI also the newest 28), not from memory. A member the view lacks is
 * refused by name however it is used: a method when it is called, a property when it is read. A member a
 * later ts-morph adds fails here until it is listed (a property) or the shape file is regenerated
 * (`scripts/ts-morph-shape.mjs`).
 *
 * Its reach: ts-morph's public instance members, over one node of each kind the fixture below holds. The
 * kinds of object are found by calling what the view answers without arguments, from a source file on;
 * what a method hands out only for an argument is not reached.
 */

/** Each public property ts-morph declares of an object the view hands out, and what reading it does. */
const PROPERTIES = {
  'CommentRange.compilerObject': 'refused',
  'Node.compilerNode': 'a stand-in that refuses each member', // `Node.isNode()` reads it
  'Project.compilerOptions': 'refused',
  'Project.manipulationSettings': 'refused',
  'Symbol.compilerSymbol': 'refused',
  'Type.compilerType': 'refused',
}

const SOURCE = `// a comment
import { b as c } from './b.js'
import * as ns from './b.js'
export { c as d }
/** doc */
@dec() export abstract class A<T> extends c implements I {
  static s = 1
  readonly u: string | T = \`a\${1}\`
  constructor(private p = 1) { super() }
  get g(): number { return this.s1 }
  set g(v) {}
  [k: string]: unknown
  async m?(...a: number[]): Promise<void> { for (const x of a) if (x) break; else continue }
}
function id<T>(x: T): T { return x }
interface I { (): void; new (): I; p?: 1n; m(): void; [k: string]: unknown }
type T1 = { [K in 'a']-?: K extends infer U ? U : never } & typeof ns & [a: string, ...b: 1[]] & I['p']
enum E { a = 1 }
namespace N { export const { a, b: [e] } = { a: null, b: [/x/g], ...ns } }
export const f = (a: string) => a satisfies string
function g(this: A<1>) { try { switch (1) { case 1: default: } } catch (e) { throw e as Error } finally { do {} while (!1) } }
const jsx = <div a="1" {...ns}><br />t{1}</div>
label: while (true) { delete ns[0]; typeof f; void 0; new A!(); i++; (1, 2); a ? b : c; break label } // trailing
`
const require = createRequire(import.meta.url)

interface Declared {
  /** Each class's public members that are no methods. */
  readonly properties: ReadonlyMap<string, readonly string[]>
  readonly methods: ReadonlyMap<string, readonly string[]>
}
/** The ts-morphs read: the two pinned under an alias, and the one eess-ts's tests import. */
const TS_MORPHS = ['ts-morph-27', 'ts-morph-28', 'ts-morph'] as const
type TsMorph = (typeof TS_MORPHS)[number]
/** The public instance members each class of `name` declares, its bases' and mixins' too. */
function declared(name: TsMorph): Declared {
  const folder = path.dirname(require.resolve(`${name}/package.json`))
  const file = fs.realpathSync(path.join(folder, 'lib', 'ts-morph.d.ts'))
  const options = { module: ts.ModuleKind.NodeNext, skipLibCheck: true, types: [] }
  const program = ts.createProgram([file], options)
  const checker = program.getTypeChecker()
  const source = program.getSourceFile(file)
  const module = source === undefined ? undefined : checker.getSymbolAtLocation(source)
  if (source === undefined || module === undefined) throw new Error(`${file} was not read`)
  const properties = new Map<string, string[]>()
  const methods = new Map<string, string[]>()
  for (const exported of checker.getExportsOfModule(module)) {
    if ((exported.flags & ts.SymbolFlags.Class) === 0) continue
    const members = checker
      .getDeclaredTypeOfSymbol(exported)
      .getProperties()
      .filter((m) => /^[a-z]/i.test(m.name))
    const callable = (m: ts.Symbol): boolean =>
      checker.getTypeOfSymbolAtLocation(m, source).getCallSignatures().length > 0
    const names = (of: ts.Symbol[]): string[] => [...new Set(of.map((m) => m.name))].sort()
    properties.set(exported.name, names(members.filter((m) => !callable(m))))
    methods.set(exported.name, names(members.filter(callable)))
  }
  return { properties, methods }
}

/** The views this file reads, one per kind of object, and one node of each kind of the fixture. */
interface Handed {
  readonly type: object
  readonly typeParameter: object
  readonly symbol: tsMorph.Symbol
  readonly comment: object
  readonly project: object
  readonly function: ArchFunction
  readonly nodes: ReadonlyMap<string, object>
  readonly commentNode: Node
  /** The same, ts-morph's own. */
  readonly real: ReadonlyMap<string, Node>
}
let dir = ''
let handed: Handed
const versions = new Map<TsMorph, Declared>()

beforeAll(() => {
  for (const v of TS_MORPHS) versions.set(v, declared(v))
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-view-members-'))
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(path.join(dir, 'src/a.tsx'), SOURCE)
  fs.writeFileSync(path.join(dir, 'src/b.ts'), 'export class b {}\n')
  const tsconfig = path.join(dir, 'tsconfig.json')
  const compilerOptions = { strict: true, target: 'es2022', module: 'nodenext', jsx: 'preserve' }
  fs.writeFileSync(tsconfig, JSON.stringify({ compilerOptions, include: ['src'] }))
  const p = project(tsconfig)
  const file = p.getSourceFiles().find((f) => f.getFilePath().endsWith('a.tsx'))
  const own = new Project({ tsConfigFilePath: tsconfig }).getSourceFile('a.tsx')
  const a = file?.getClass('A')
  const symbol = a?.getSymbol()
  const type = a?.getProperties()[1]?.getType()
  const typeParameter = file
    ?.getFunctions()
    .find((f) => f.getName() === 'id')
    ?.getParameters()[0]
    ?.getType()
  const comment = file?.getStatements()[0]?.getLeadingCommentRanges()[0]
  const commentNode = file?.getDescendants().find((n) => n.getKindName().endsWith('CommentTrivia'))
  const fn = functions(p).subjects()[0]
  if (!file || !own || !a || !symbol || !type || !typeParameter || !comment || !commentNode || !fn)
    throw new Error('not read')
  const nodes = new Map<string, object>()
  for (const n of [file, ...file.getDescendants()]) nodes.set(n.getKindName(), n)
  const real = new Map<string, Node>()
  for (const n of [own, ...own.getDescendants()]) real.set(n.getKindName(), n)
  handed = {
    type,
    typeParameter,
    symbol,
    comment,
    project: file.getProject(),
    function: fn,
    nodes,
    commentNode,
    real,
  }
})
afterAll(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

/** A member of `o`, read as a rule written in JavaScript reads it. */
const read = (o: object, name: string): unknown => Reflect.get(o, name)
/** `v`, an object. */
function objectOf(v: unknown): object {
  if (typeof v !== 'object' || v === null) throw new Error(`${typeof v}, not an object`)
  return v
}
let text = ''
expect.extend({
  isPrinted(received: unknown) {
    text = this.utils.stringify(received, 2)
    return { pass: true, message: () => text }
  },
})
/** `v` as Vitest prints the values of a failed assertion. */
function printed(v: object): string {
  callMethod(expect(v), 'isPrinted')
  return text
}
/** `v` flattened as lodash, underscore and Ramda do it: an array-like is a value with a numeric `length`. */
function flattened(v: object): object[] {
  if (typeof read(v, 'length') !== 'number') return [v]
  return Object.values(v).flatMap((each: unknown) => flattened(objectOf(each)))
}
/** What `f` throws. */
function thrown(f: () => unknown): unknown {
  try {
    f()
  } catch (error) {
    return error
  }
  return undefined
}
/** The refusal of `name` by name: the view's own error, which declines the rule, caught or not. */
function refused(f: () => unknown, name: string): boolean {
  const error = thrown(f)
  return error instanceof EessViewError && error.message.startsWith(`${name} on `)
}
/** Each view with the ts-morph class it stands in for, and its label here. */
const views = (): [label: string, of: string, view: object][] => [
  ['Type', 'Type', handed.type],
  ['Type', 'TypeParameter', handed.typeParameter],
  ['Symbol', 'Symbol', handed.symbol],
  ['CommentRange', 'CommentRange', handed.comment],
  ['Project', 'Project', handed.project],
  ...[...handed.nodes].map(([kind, view]): [string, string, object] => [
    'Node',
    // ts-morph 28 reads `</` as two tokens, the view as one (bug 0749): a token is a plain `Node`.
    handed.real.get(kind)?.constructor.name ?? 'Node',
    view,
  ]),
]
const membersOf = (d: Declared, of: 'properties' | 'methods', name: string): readonly string[] => {
  const members = d[of].get(name)
  if (members === undefined) throw new Error(`ts-morph declares no ${name}`)
  return members
}

describe.each(TS_MORPHS)('what the view answers of the members of %s (bug 0743)', (v) => {
  const of = (): Declared => versions.get(v) ?? declared(v)

  it('every property ts-morph declares is listed, and answered or refused by name when read', () => {
    const found: Record<string, string> = {}
    for (const [label, name, view] of views())
      for (const p of membersOf(of(), 'properties', name)) {
        const said = refused(() => read(view, p), p)
          ? 'refused'
          : refused(() => Reflect.get(Object(read(view, p)), 'flags'), `${p}.flags`)
            ? 'a stand-in that refuses each member'
            : `silent: ${typeof read(view, p)}`
        expect([`${label}.${p}`, found[`${label}.${p}`] ?? said]).toEqual([`${label}.${p}`, said])
        found[`${label}.${p}`] = said
      }
    expect(found).toEqual(PROPERTIES)
    expect(handed.nodes.size).toBeGreaterThan(90)
  })

  it('every method ts-morph declares is a function of the view, which refuses by name where it has none', () => {
    const answers: Record<string, (name: string) => boolean> = {
      Type: (m) => m in TypeView.prototype,
      Symbol: (m) => m in SymbolView.prototype,
      Node: (m) => m in NodeView.prototype,
      CommentRange: (m) => !['getSourceFile', 'wasForgotten'].includes(m),
      Project: (m) => ['getCompilerOptions', 'getSourceFiles'].includes(m),
    }
    const wrong: string[] = []
    const counted = { answered: 0, refused: 0 }
    for (const [label, name, view] of views())
      for (const m of membersOf(of(), 'methods', name)) {
        const f = read(view, m)
        const has = answers[label]?.(m) === true
        counted[has ? 'answered' : 'refused']++
        if (typeof f !== 'function') wrong.push(`${name}.${m} is ${typeof f}`)
        // The view's prototype is ts-morph's class (bug 0748), whose methods answer in no view's place.
        else if (f === Reflect.get(Object.getPrototypeOf(view), m) && label !== 'CommentRange')
          wrong.push(`${name}.${m}() is ts-morph's own`)
        else if (!has && !refused(() => Reflect.apply(f, view, []), `${m}()`))
          wrong.push(`${name}.${m}() is not refused by name`)
      }
    expect(wrong).toEqual([])
    expect(counted.answered).toBeGreaterThan(1000)
    expect(counted.refused).toBeGreaterThan(1000)
  })

  it("a member is in the view where it is in ts-morph's object, and not where it is not", () => {
    const wrong: string[] = []
    const ofNodes = new Set<string>()
    for (const [label, name, view] of views()) {
      const methods = membersOf(of(), 'methods', name)
      for (const m of [...methods, ...membersOf(of(), 'properties', name)])
        if (!(m in view)) wrong.push(`${m} is not in a ${name}`)
      if (label === 'Node') for (const m of methods) ofNodes.add(m)
    }
    for (const [kind, view] of handed.nodes)
      for (const m of ofNodes)
        if (
          !(m in (handed.real.get(kind) ?? Node.prototype)) &&
          (m in view || read(view, m) !== undefined)
        )
          wrong.push(`${m} is in a ${kind}`)
    expect(wrong).toEqual([])
  })
})

/** The names of the methods `o` answers, its own or its classes'. */
function methodsOf(o: object): string[] {
  const names = new Set<string>()
  for (let p: unknown = o; typeof p === 'object' && p !== null && p !== Object.prototype; ) {
    for (const [n, d] of Object.entries(Object.getOwnPropertyDescriptors(p)))
      if (!n.startsWith('_') && n !== 'constructor' && typeof d.value === 'function') names.add(n)
    p = Object.getPrototypeOf(p)
  }
  return [...names]
}
/** What an object the view handed out is: which of the views above, or plain data (no methods). */
function kindOf(o: object): string {
  if (isNativeView(o)) return 'Node'
  if (o instanceof tsMorph.Type) return 'Type'
  if (o instanceof tsMorph.Symbol) return 'Symbol'
  const methods = methodsOf(o)
  if (methods.length === 0) return 'data'
  if (methods.includes('getNode')) return 'ArchFunction'
  if (methods.includes('getCompilerOptions')) return 'Project'
  return o.constructor === handed.comment.constructor
    ? 'CommentRange'
    : `another: ${methods.join()}`
}

/** ts-morph's guards of its own comment nodes. */
const COMMENT_GUARDS = [
  (n: Node) => Node.isCommentStatement(n),
  (n: Node) => Node.isCommentClassElement(n),
  (n: Node) => Node.isCommentTypeElement(n),
  (n: Node) => Node.isCommentObjectLiteralElement(n),
  (n: Node) => Node.isCommentEnumMember(n),
]

describe('the objects the view hands out (bug 0743)', () => {
  it('each is of a kind listed above, behind the guard that refuses', () => {
    const kinds = new Set<string>()
    const bare = new Set<string>()
    const seen = new Set<string>()
    const queue: unknown[] = [...handed.nodes.values(), handed.function]
    while (queue.length > 0) {
      const o = queue.pop()
      if (typeof o !== 'object' || o === null) continue
      if (Array.isArray(o) || o instanceof Map) {
        for (const each of o.values()) queue.push(each)
        continue
      }
      const kind = kindOf(o)
      if (kind !== 'data' && !util.types.isProxy(o)) bare.add(kind)
      const named = { Type: 'getText', Symbol: 'getName' }[kind]
      const text = named === undefined ? '' : String(callMethod(o, named))
      const key = `${kind} ${isNativeView(o) ? o.getKindName() : text}`
      if (seen.has(key)) continue
      seen.add(key)
      kinds.add(kind)
      // What a method hands out for no argument; one that needs an argument throws, and hands nothing.
      for (const m of methodsOf(o)) thrown(() => queue.push(callMethod(o, m)))
    }
    const listed = Object.keys(PROPERTIES).map((p) => p.split('.')[0] ?? '')
    expect([...kinds].sort()).toEqual([...new Set(['ArchFunction', 'data', ...listed])].sort())
    // No proxy: a comment range refuses each member of ts-morph's itself, so it can be cloned, and an
    // `ArchFunction`, eess-ts's own, answers every member it has.
    expect([...bare].sort()).toEqual(['ArchFunction', 'CommentRange'])
  })

  it("a comment range prints, serialises and is cloned as ts-morph's own, without its file", () => {
    const { comment } = handed
    const real = handed.real.get('SourceFile')
    const first = Node.isSourceFile(real) ? real.getStatements()[0] : undefined
    const [own] = first?.getLeadingCommentRanges() ?? []
    expect(own?.getText()).toBe('// a comment')
    for (const answer of ['getPos', 'getEnd', 'getWidth', 'getText', 'getKind'])
      expect([answer, callMethod(comment, answer)]).toEqual([answer, callMethod(own, answer)])
    expect(util.inspect(comment)).toBe('CommentRange {}')
    expect(JSON.stringify({ comment })).toBe('{"comment":{}}')
    expect(structuredClone(comment)).toEqual({})
    expect(Object.keys({ ...comment })).toEqual([])
  })

  it('a property the view lacks is refused by every use that reads it', () => {
    const { type } = handed
    const uses: Record<string, () => unknown> = {
      truthiness: () => (read(type, 'compilerType') ? 1 : 2),
      typeof: () => typeof read(type, 'compilerType'),
      equality: () => read(type, 'compilerType') === undefined,
      destructuring: () => {
        const { compilerType }: { compilerType?: unknown } = type
        return compilerType
      },
      'optional chaining': () => read(type, 'compilerType')?.toString(),
    }
    for (const [use, f] of Object.entries(uses))
      expect([use, refused(f, 'compilerType')]).toEqual([use, true])
    // The refusal says what to ask instead.
    expect(() => read(type, 'compilerType')).toThrow(
      'does not answer this property (decision 4344); ask the Type itself: isUnion(), ',
    )
    expect(() => read(handed.symbol, 'compilerSymbol')).toThrow(
      'ask the Symbol itself: isAlias(), ',
    )
    // A spread copies what the object owns: ts-morph's `compilerType` is its class's, so it has none either.
    expect(Object.keys({ ...type })).not.toContain('compilerType')
  })

  it("a name ts-morph's objects have not is undefined, as on them", () => {
    const real: Record<string, object> = {
      Type: tsMorph.Type.prototype,
      Symbol: tsMorph.Symbol.prototype,
      CommentRange: tsMorph.CommentRange.prototype,
      Project: Project.prototype,
      Node: Node.prototype,
    }
    // What lodash, Ramda, rxjs, mobx, Immutable, the printers and `await` ask of any value.
    const asked = ['length', 'message', 'next', 'then', 'toJSON', 'lift', 'isMobXAtom', 'size', '0']
    const printers = ['asymmetricMatch', 'inspect', 'nodeType', 'nodeName', 'tagName', '$$typeof']
    for (const [label, , view] of views())
      for (const name of [...asked, ...printers, '@@__IMMUTABLE_ITERABLE__@@', 'aName']) {
        expect([label, name, name in (real[label] ?? {})]).toEqual([label, name, false])
        expect([label, name, name in view, read(view, name)]).toEqual([
          label,
          name,
          false,
          undefined,
        ])
      }
  })

  it("a node's compilerNode is one object, and refuses each way its members are read", async () => {
    const node = handed.nodes.get('ClassDeclaration') ?? {}
    const compilerNode = objectOf(read(node, 'compilerNode'))
    expect(read(node, 'compilerNode') === compilerNode).toBe(true)
    expect(read(handed.nodes.get('SourceFile') ?? {}, 'compilerNode') === compilerNode).toBe(false)
    const uses: Record<string, () => unknown> = {
      'compilerNode.kind': () => read(compilerNode, 'kind'),
      'compilerNode.name': () => 'name' in compilerNode,
      'compilerNode.pos': () => Object.hasOwn(compilerNode, 'pos'),
      'compilerNode.toJSON': () => JSON.stringify(compilerNode),
      compilerNode: () => ({ ...compilerNode }),
    }
    for (const [says, f] of Object.entries(uses))
      expect([says, refused(f, says)]).toEqual([says, true])
    expect(refused(() => Object.keys(compilerNode), 'compilerNode')).toBe(true)
    expect((await Promise.resolve(compilerNode)) === compilerNode).toBe(true)
  })

  it("ts-morph's guards and eess-ts's tell the views apart without a refusal", () => {
    const node = handed.nodes.get('ClassDeclaration')
    expect(Node.isNode(node) && Node.isClassDeclaration(node) && Node.hasStructure(node)).toBe(true)
    // ts-morph's guards of its comment nodes read `compilerNode._commentKind`, which no other node has.
    for (const [kind, view] of handed.nodes) {
      const real = handed.real.get(kind)
      if (real === undefined || !Node.isNode(view) || kind.endsWith('CommentTrivia')) continue
      for (const guard of COMMENT_GUARDS) expect([kind, guard(view)]).toEqual([kind, guard(real)])
    }
    expect(() => Node.isCommentStatement(handed.commentNode)).toThrow(
      'compilerNode._commentKind on ',
    )
    // What eess-ts asks of an element it is handed: an `ArchFunction` is no node, and a symbol has a name.
    expect(haveNameMatching(/./).test(handed.function)).toBe(true)
    expect(haveNameMatching(/^A$/).test(handed.symbol)).toBe(true)
    for (const other of [
      handed.type,
      handed.symbol,
      handed.comment,
      handed.project,
      handed.function,
    ])
      expect([Node.isNode(other), isNode(other), 'getKindName' in other]).toEqual([
        false,
        false,
        false,
      ])
  })

  it('a frozen view answers its members, and refuses the class it can no longer name (bug 0748)', () => {
    // A project of its own, so no other test is handed the frozen view.
    const tsconfig = path.join(dir, 'tsconfig.frozen.json')
    fs.writeFileSync(tsconfig, JSON.stringify({ files: ['src/b.ts'] }))
    const node = Object.freeze(project(tsconfig).getSourceFiles()[0]?.getClass('b'))
    if (node === undefined) throw new Error('not read')
    expect(node.getName()).toBe('b')
    expect(node.constructor).toBe(tsMorph.ClassDeclaration)
    expect(() => node instanceof tsMorph.ClassDeclaration).toThrow(
      /^the class \(`instanceof`, `constructor`\) on a ClassDeclaration \(.*\): the view was frozen/,
    )
  })

  it('printing, comparing, awaiting or serialising a view is no refusal', async () => {
    const all = [
      ...views().map(([label, , view]) => [label, view] as const),
      ['ArchFunction', handed.function] as const,
    ]
    for (const [label, view] of all.filter(([l], i) => l !== 'Node' || i % 20 === 0)) {
      const before = refusals
      util.inspect(view, { depth: 1 })
      util.inspect(view, { depth: 0, showProxy: true })
      util.format('%s %o', label, { view: label })
      expect(printed(view).length).toBeGreaterThan(10)
      thrown(() => JSON.stringify(view, (k, v: unknown) => (k === '' ? v : undefined)))
      expect(callMethod(view, 'toString')).toBe('[object Object]')
      expect(flattened([[view], view])).toEqual([view, view])
      const asked = ['toString', 'constructor', Symbol.iterator, Symbol.toPrimitive]
      expect(asked.map((name) => name in view)).toEqual([true, true, false, false])
      expect(await Promise.resolve(view)).toBe(view)
      // What a failing assertion does with a view: compares it, then prints it.
      for (const fails of [() => expect(view).toBe(1), () => expect(view).toEqual({ a: 1 })])
        expect(thrown(fails)).toHaveProperty('name', 'AssertionError')
      expect([label, refusals - before]).toEqual([label, 0])
    }
  })
})
