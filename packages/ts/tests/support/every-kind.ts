/**
 * A project whose files hold nearly every kind of node a TypeScript file can (bug 0748), each piece in a
 * file of its own, so one the native engine builds no view of costs only itself. Written for its kinds,
 * not its sense: `checkJs` and errors of type are of no matter here.
 */
const KEYWORDS_AND_OPERATORS =
  'let a: any, b: any;' +
  '<= >= == != === !== ** % << >> >>> ^ && || ?? -= *= **= /= %= <<= >>= >>>= &= |= &&= ??= ^='
    .split(' ')
    .map((o) => `a ${o} b`)
    .join(';') +
  '; a instanceof b; a = false; a = [...a]; type Q = A.B.C; type T = [string?]; class Z { public a = 1; protected b = 2; override c() {} }; using u = a; {;}\n'

const PIECES = [
  `#!/usr/bin/env node
// first
import type X, { type Y } from './b.js'`,
  `import eq = require('./b.js')`,
  `import json from './x.json' with { type: 'json' }
import './b.js'
export * from './b.js'
export * as q from './b.js'
import * as ns from './b.js'
export { ns as d }`,
  `export default 5`,
  `export = 5`,
  `/** @template T @param {string} a - x @returns {number} @deprecated no @see b @throws {Error} @this {A} @type {string} @typedef {{a:1}} Foo @callback Cb @enum {1} @private @public @protected @readonly @override @augments {A} @implements {I} @author me @class @satisfies {X} @import {A} from "b" @overload @extends {A} */
function js<const in out T extends string = 'a'>(a: string, ...b: any[]): asserts a is string {}`,
  `@dec() export abstract class A<T> extends c implements I { // c1
  // c2
  accessor x = 1; static { let y; } #p = 1; declare z: number; abstract q(): void; ;
  constructor(private p = 1) { super() }
  readonly u: string | T = \`a\${1}\`
  get g(): number { return 1 }
  set g(v) {}
  [k: string]: unknown
  async m?(...a: number[]) { super.m(); super['m'](); return #p in this; new.target; import.meta; return }
  // last
}`,
  `interface J { // i1
  // i2
  (): void; new (): I; a: string; m(): void
}`,
  `type L = { // t
  a?: string; readonly [k: string]: string | undefined; get x(): number; set x(v) }`,
  `const o = {
  // o1
  a, b: 1, ...o, get c() { return 1 }, set c(v) {}, d() {}, async *e() { yield* 1; await 2 }, ['x']: 1, 'y': 2, 3: 4 }`,
  `enum F {
  // e1
  a = 1, 'b' }`,
  `declare module 'x' { export const a: unique symbol }`,
  `declare global { var g: bigint }`,
  `namespace A.B {
 // n
}`,
  `let [p, , ...r] = [1, 2, , 3]; ({ p, q: r } = o as any); [p, r] = r;`,
  `p += 1; p ||= 2; p = <number>1; p = r!; p = a?.b?.[1]?.(2); p = \`x\${1}y\${2}z\`; p = tag\`a\`; p = /a/g; p = 1n; p = -1; p = +1; p = ~1; p = !1; p = i--; p = --i;`,
  `for (let i = 0; i < 1; i++) continue; for (const k in o) {} label: while (true) { break label } do {} while (!1)`,
  `for await (const k of o) {}`,
  `with (o) {}`,
  `debugger; if (1) {} else if (2) {} switch (1) {
 // s
 case 1:
  // s2
  break
 default:
}
try {} catch (e) { throw e satisfies any } finally {}; delete o[0]; typeof o; void 0; new A!(); (1, 2); a ? b : c`,
  `type M = keyof L | typeof import('./b.js').b | import('./b.js').b | \`a\${string}b\` | (new () => void) | (abstract new () => A) | ((x: this) => x is string) | null | undefined | void | never | unknown | any | object | symbol | boolean | -1 | 'a' | [a?: string, ...string[]] | string[] | (1) | L['a'] | { +readonly [K in 'a' as K]+?: 1 } | readonly 1[]
type C = { [K in 'a']-?: K extends infer U ? U : never } & typeof o`,
  `const s = class D extends (b as any)<string> {
  // d1
}, u = function* named() {}, w = async () => await import('./b.js'), x2 = b<string>, x3 = new Map<string, number>()`,
  `function ov(a: 1): 1
function ov(a: any) { var z = arguments; return a }
function id<T>(x: T): T { return x }`,
  `import defer * as ns from './b.js'`,
  KEYWORDS_AND_OPERATORS,
]
/** JSDoc types and links only a JavaScript file holds. */
const JS = [
  '/** {@link b} text {@linkcode c} x {@linkplain d} \n * @foo bar */ let z1;',
  '/** @type {function(string): number} */ let z2;',
  '/** @type {!string} */ let z3;',
  '/** @param {Object} o\n * @param {string} o.a */ function h(o) {}\n/** @typedef {Object} T\n * @property {string} a */\n',
]

/** The files of the project, by their path under its `src`. */
export const EVERY_KIND: Readonly<Record<string, string>> = {
  ...Object.fromEntries(PIECES.map((text, i) => [`p${String(i)}.ts`, `${text}\n`])),
  ...Object.fromEntries(JS.map((text, i) => [`j${String(i)}.js`, text])),
  'b.ts': 'export class b {}\n',
  'ns.d.ts': 'export as namespace Foo;\nexport {}\n',
  'jsx.tsx': `const a = <><a.b x='1' y={2} {...q} n:s="1" />{/* c */}{...k} text &amp; <></><br /></>
const c = <div a="1" {...ns}>t{1}</div>
@d @e() class Q { @f m(@g a) {} }
export {}
`,
  'x.json': '{"type":1}',
}
/** The compiler options its tsconfig takes. */
export const EVERY_KIND_OPTIONS = {
  jsx: 'preserve',
  allowJs: true,
  checkJs: true,
  resolveJsonModule: true,
  skipLibCheck: true,
  types: [],
}
