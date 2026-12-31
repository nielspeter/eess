import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import * as tsMorph from 'ts-morph'
import { Scope, type ClassDeclaration } from 'ts-morph'
import { classes, createViolation, defineCondition, project } from '../../src/index.js'
import { callMethod } from '../../src/native-read.js'
import { isNativeView } from '../../src/native-view.js'

/**
 * Bug 1274: what the view answers of a node's modifiers and of its JSDoc, held against ts-morph 27's
 * and 28's own answers, asked of every node that has the method, over the files below and over every
 * fixture project of eess-ts. A node is paired with ts-morph's by its kind's name and its place.
 */

const require = createRequire(import.meta.url)
const VERSIONS = ['ts-morph-27', 'ts-morph-28'] as const

/** The keywords a modifier may be, each a name of `SyntaxKind`. */
const KEYWORDS = [
  'AbstractKeyword',
  'AccessorKeyword',
  'AsyncKeyword',
  'ConstKeyword',
  'DeclareKeyword',
  'DefaultKeyword',
  'ExportKeyword',
  'OverrideKeyword',
  'PrivateKeyword',
  'ProtectedKeyword',
  'PublicKeyword',
  'ReadonlyKeyword',
  'StaticKeyword',
]
const TEXTS = ['static', 'readonly', 'export', '@dec()', 'nothing']
const KEYWORD_OF = ['Abstract', 'Async', 'Declare', 'Default', 'Export', 'Override', 'Readonly']

/** Each method held here, and what it is asked with: a kind is given by its name. */
const ASKED: Record<string, readonly (readonly string[])[]> = {
  getModifiers: [[]],
  hasModifier: [...KEYWORDS.map((k) => ['kind', k]), ...TEXTS.map((t) => ['text', t])],
  getFirstModifierByKind: KEYWORDS.map((k) => ['kind', k]),
  getFirstModifierByKindOrThrow: KEYWORDS.map((k) => ['kind', k]),
  isStatic: [[]],
  isReadonly: [[]],
  isAmbient: [[]],
  isParameterProperty: [[]],
  hasScopeKeyword: [[]],
  getScopeKeyword: [[]],
  hasAccessorKeyword: [[]],
  hasOverrideKeyword: [[]],
  hasExportKeyword: [[]],
  hasDefaultKeyword: [[]],
  ...Object.fromEntries(
    [...KEYWORD_OF, 'Static'].flatMap((k) => [
      [`get${k}Keyword`, [[]]],
      [`get${k}KeywordOrThrow`, [[]]],
    ]),
  ),
  getJsDocs: [[]],
  isMultiLine: [[]],
  getInnerText: [[]],
  getDescription: [[]],
  getTags: [[]],
  getComment: [[]],
  getCommentText: [[]],
  getTagName: [[]],
  getTagNameNode: [[]],
}

const FILES: Record<string, string> = {
  'src/a.ts': `/** The class.
 *
 * Two lines, and {@link B} of it, and {@linkcode B b} and {@linkplain https://x.example/ there}.
 * @deprecated since 2
 * @see B
 * @template T the type
 */
@dec() export abstract class A<const T, in out U = T> extends B<T> implements I {
  /** one line */
  static readonly s: number = 1
  /** first */
  /** second, of two */
  declare readonly q?: string
  private static accessor z = 1
  protected override x!: T
  /***/
  y = 1
  /** */
  readonly w = 1
  #hidden = 2
  /**
   * @param a the numbers
   *   and more of them
   * @returns {Promise<void>} nothing
   */
  @dec() protected static async m<V>(...a: number[]): Promise<void> { for (const x of a) await x }
  public abstract n(): void
  /**\tA tab, and no star
     here
        * a star after more space  */
  get g(): number { return 1 }
  /* no doc */ set g(v) {}
  /** of a constructor */
  constructor(/** of a parameter */ private readonly p: number, override x: T, readonly t = 1, public r?: string, plain = 2) { super() }
  static { /** in a block */ const inside = 1 }
  /** an index */ readonly [k: string]: unknown
}
declare function dec(): any
declare class B<T> { x: T; static readonly q: string; m(): void }
/** an interface */
export interface I { /** a member */ readonly a?: string; /** a call */ (): void; m(): void; get b(): string }
/** a type */
export type T1 = { /** in a type */ readonly k: 1 }
/** an enum */
export const enum E { /** a member */ a = 1 }
/** a namespace */
declare namespace N { class C { m(): void } namespace M { function f(): void; const v: number; interface J { z: 1 } } }
namespace O { export class C {} }
type T2 = abstract new () => A<1, 1>
type T3 = [/** named */ a: string, b?: 1]
`,
  'src/b.ts': `/** default */
export default async function f<T>(/** a param */ a: string = 'x', ...b: T[]): Promise<void> { class Inner { static k = 1 } }
/**
 * of a statement
 * @internal
 */
export const arrow = /** of the arrow */ async <T,>(a: T): Promise<T> => a, second = function named(a: number) { return a }
const ce = class Named { static readonly p = 1; private q = 2 }
export declare const d: number
const o = { /** a property */ p: 1, /** a method */ async m() {}, get g() { return 1 } }
/** a first
 * @example
 * \`\`\`ts
 * f() // @notATag
 * \`\`\`
 * @author Some One <some.one@example.com>
 * @unknownTag with words {@link f}
 * @throws {Error} always
 * @default 1
 */
let last = 1
if (1) { /** detached */ }
/** a label */
label: for (;;) { switch (last) { /** a case */ case 1: break label } }
/** at the end */
`,
  'src/j.tsx': `const Menu = { Item: () => null }
/** an element */
export const open = <Menu.Item></Menu.Item>, own = <div />
`,
  'src/crlf.ts':
    '/**\r\n * With CRLF.\r\n * @remarks and more\r\n *   of it\r\n */\r\nexport class R {\r\n\t/** æøå 🎉 {@link R} */\r\n\tprivate a = 1\r\n}\r\n',
  'src/c.js': `/** @private */
class J {
  /** @protected */
  a = 1
  /** @readonly */
  static b = 2
  /** @type {string} the type */
  c
  /** @param {number} [x=1] - a number @returns {void} */
  m(x) {}
}
/** @typedef {{ a: string }} Def the definition */
/** @callback Cb
 * @param {string} s
 */
exports.J = J
`,
  'src/tags.js': `/**
 * @class
 * @extends {Base<string>} the base
 * @implements {Other}
 * @author Some One <some.one@example.com> and more
 * @see {@link Base} for more
 */
class T extends Base {
  /** @override of the base */ a() {}
  /** @this {T} it
   * @return {number} a number
   * @overload */
  b() { return 1 }
  /** @public
   * @template {string} K a key
   * @throws {Error} if
   *
   *   it does
   */
  c() {}
}
/** @enum {number} numbers */
const n = { a: 1 }
/** @satisfies {Other} */
const o = {}
/** @import { b } from './b.js' */
`,
  'src/equals.d.cts': `/** an import */
export import fs = require('node:fs')
import path = require('node:path')
/** of the export */
export = path
`,
  'src/x.d.css.ts': 'export class S { m(): void }\n',
  'src/e.d.ts': `/** declared */
export class K { static readonly a: string; private b: string }
export function g(): void
export interface L { a: 1 }
`,
}

let dir = ''
beforeAll(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-modifiers-'))
  fs.mkdirSync(path.join(dir, 'src'))
  for (const [name, text] of Object.entries(FILES)) fs.writeFileSync(path.join(dir, name), text)
  const compilerOptions = {
    strict: true,
    target: 'es2022',
    module: 'nodenext',
    allowJs: true,
    jsx: 'preserve',
    noEmit: true,
  }
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions, include: ['src'] }),
  )
})
afterAll(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

const isObject = (v: unknown): v is object => typeof v === 'object' && v !== null
/** The kinds as `v`, a ts-morph, numbers them. */
const kindsOf = (v: unknown): unknown => (isObject(v) ? Reflect.get(v, 'SyntaxKind') : undefined)
const isNode = (v: unknown): v is object =>
  isObject(v) && typeof Reflect.get(v, 'getKindName') === 'function'
/** A node by its kind and place, which say the same in each ts-morph. */
const named = (n: object): string =>
  ['getKindName', 'getStart', 'getEnd'].map((m) => String(callMethod(n, m))).join(' ')
/** What was answered: a node by its name, a list by its members', anything else as it is. */
const said = (v: unknown): unknown => (Array.isArray(v) ? v.map(said) : isNode(v) ? named(v) : v)
/** What `n` answers `m` with, or the first line of what it throws. */
function answer(n: object, m: string, args: readonly unknown[]): unknown {
  try {
    return said(callMethod(n, m, ...args))
  } catch (error) {
    return error instanceof Error ? `threw ${error.message.split('\n')[0] ?? ''}` : error
  }
}

interface Held {
  readonly wrong: string[]
  /** The files eess builds no view of: their nodes are ts-morph's own, and prove nothing. */
  readonly unviewed: string[]
  /** How many answers were compared of each method, and how many said more than nothing. */
  readonly compared: Record<string, number>
  readonly told: Record<string, number>
}
/** Each answer the view of a project's files under `folder` gives beside ts-morph `version`'s own. */
function held(
  version: (typeof VERSIONS)[number],
  tsconfig: string,
  folder: string,
  asked = Object.entries(ASKED),
): Held {
  const loaded: unknown = require(version)
  const Project: unknown = isObject(loaded) ? Reflect.get(loaded, 'Project') : undefined
  if (typeof Project !== 'function') throw new Error(`${version} has no Project`)
  const own: unknown = Reflect.construct(Project, [{ tsConfigFilePath: tsconfig }])
  if (!isObject(own)) throw new Error('no project')
  const out: Held = { wrong: [], unviewed: [], compared: {}, told: {} }
  for (const file of project(tsconfig).getSourceFiles()) {
    const real = callMethod(own, 'getSourceFile', file.getFilePath())
    if (!isObject(real) || !file.getFilePath().startsWith(folder)) continue
    if (!isNativeView(file.getDescendants()[0] ?? file)) {
      out.unviewed.push(file.getBaseName())
      continue
    }
    const listed = callMethod(real, 'getDescendants')
    const byName = new Map(
      (Array.isArray(listed) ? listed.filter(isNode) : []).map((n) => [named(n), n]),
    )
    for (const view of file.getDescendants()) {
      const node = byName.get(named(view))
      if (node === undefined) continue // ts-morph 28 reads a closing tag's `</` as two tokens
      for (const [m, asks] of asked) {
        if (typeof Reflect.get(node, m) !== 'function') continue
        for (const [is, value] of asks) {
          const args = (of: unknown): unknown[] =>
            is === undefined
              ? []
              : is === 'kind' && isObject(of)
                ? [Reflect.get(of, value ?? '')]
                : [value]
          const theirs = answer(node, m, args(kindsOf(loaded)))
          const ours = answer(view, m, args(tsMorph.SyntaxKind))
          out.compared[m] = (out.compared[m] ?? 0) + 1
          const nothing = theirs === false || theirs === undefined || theirs === ''
          if (!nothing && !(Array.isArray(theirs) && theirs.length === 0))
            out.told[m] = (out.told[m] ?? 0) + 1
          if (JSON.stringify(ours) !== JSON.stringify(theirs))
            out.wrong.push(
              `${file.getBaseName()} ${named(view)} ${m}(${value ?? ''}): ${JSON.stringify(ours)} where ts-morph says ${JSON.stringify(theirs)}`,
            )
        }
      }
    }
  }
  return out
}

describe.each(VERSIONS)("a node's modifiers and its JSDoc, as %s answers them (bug 1274)", (v) => {
  it('over a file of every form', () => {
    const { wrong, unviewed, compared, told } = held(v, path.join(dir, 'tsconfig.json'), dir)
    expect(wrong).toEqual([])
    expect(unviewed).toEqual([])
    // None is held to nothing: each is asked, and each says something somewhere.
    expect(Object.keys(ASKED).filter((m) => compared[m] === undefined)).toEqual([])
    expect(Object.keys(ASKED).filter((m) => told[m] === undefined)).toEqual([])
  })

  it('over the files of the fixture projects of eess-ts, read as one project', () => {
    const fixtures = path.join(import.meta.dirname, '..', 'fixtures')
    const all = path.join(dir, 'tsconfig.fixtures.json')
    const compilerOptions = { target: 'es2022', module: 'nodenext', jsx: 'preserve', noEmit: true }
    const exclude = [path.join(fixtures, 'does-not-load')]
    fs.writeFileSync(all, JSON.stringify({ compilerOptions, include: [fixtures], exclude }))
    // What `…OrThrow` throws is held above: ts-morph takes long to say where a node stands.
    const asked = Object.entries(ASKED).filter(([m]) => !m.endsWith('OrThrow'))
    const { wrong, unviewed, compared } = held(v, all, fixtures, asked)
    expect(wrong).toEqual([])
    expect(unviewed).toEqual([])
    expect(compared['getModifiers']).toBeGreaterThan(1000)
    expect(compared['getComment']).toBeGreaterThan(20)
  })
})

describe("a condition of one's own (bug 1274)", () => {
  it('has a method that finds nothing say its own words', () => {
    const [file] = project(path.join(dir, 'tsconfig.json')).getSourceFiles()
    const property = file?.getClass('A')?.getProperties()[0]
    expect(() => property?.getAbstractKeywordOrThrow('own words')).toThrow(/^own words$/)
    expect(() => property?.getAbstractKeywordOrThrow(() => 'made')).toThrow(/^made$/)
  })

  it('asks isStatic(), isReadonly() and getJsDocs(), and finds what it is about', () => {
    const noPublicFields = defineCondition<ClassDeclaration>('have no open field', (all, context) =>
      all.flatMap((cls) =>
        cls
          .getProperties()
          .filter((p) => p.getScope() === Scope.Public && !(p.isStatic() && p.isReadonly()))
          .map((p) => createViolation(p, `${p.getName()} is open`, context)),
      ),
    )
    const documented = defineCondition<ClassDeclaration>('say what they do', (all, context) =>
      all.flatMap((cls) =>
        cls
          .getMethods()
          .filter((m) => !m.getJsDocs().some((d) => d.getTags().length > 0))
          .map((m) => createViolation(m, `${m.getName()} says nothing`, context)),
      ),
    )
    const p = project(path.join(dir, 'tsconfig.json'))
    const found = (condition: typeof documented): string[] =>
      classes(p)
        .that()
        .haveNameMatching(/^A$/)
        .should()
        .satisfy(condition)
        .violations()
        .map((v) => v.message)
    expect(found(noPublicFields)).toEqual([
      'q is open',
      'y is open',
      'w is open',
      '#hidden is open',
    ])
    expect(found(documented)).toEqual(['n says nothing'])
  })
})
