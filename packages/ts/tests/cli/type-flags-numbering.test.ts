import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0734, ADR-025 clause 6 as amended: every enum value that crosses the view is written in the
 * numbering of the TypeScript the adopter's own ts-morph carries, as 1.0.2 wrote it (its checker was
 * ts-morph's TypeScript); the project's own TypeScript decides what a type is (bug 0725). These drive
 * the BUILT command line over a project on eess-ts's own TypeScript (5.9) with a stand-in ts-morph
 * whose TypeScript numbers its enums otherwise: `TypeFlags` as TypeScript 6.0.2 does (its table below,
 * read from typescript@6.0.2, where 64 of 71 values differ from 5.9's), and `ObjectFlags`,
 * `SymbolFlags` and `TypeFormatFlags` with their bits mirrored. The stand-in is eess-ts's own
 * TypeScript under those tables, so only the numbering differs; it writes a marker when loaded, so a
 * run that never needs it shows it was never read.
 */

const PKG = path.resolve(import.meta.dirname, '../..')
const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const OWN = createRequire(path.join(PKG, 'package.json')).resolve('typescript')
const tmpDirs: string[] = []

type Table = Record<string, number>

/** TypeScript's own enum `name` (eess-ts's 5.9), as the checker numbers it. */
function own(name: string): Table {
  const ts: unknown = createRequire(path.join(PKG, 'package.json'))('typescript')
  const e: unknown = typeof ts === 'object' && ts !== null ? Reflect.get(ts, name) : undefined
  return Object.fromEntries(
    Object.entries(typeof e === 'object' && e !== null ? e : {}).filter(
      (x): x is [string, number] => typeof x[1] === 'number',
    ),
  )
}

/** `table` with its bits mirrored (bit `i` of 0..30 to bit `30 - i`), combinations recombined. */
function mirrored(table: Table): Table {
  const mirror = (v: number): number => {
    let out = 0
    for (let i = 0; i <= 30; i++) if ((v & (1 << i)) !== 0) out |= 1 << (30 - i)
    return v < 0 ? v : out
  }
  return Object.fromEntries(Object.entries(table).map(([k, v]) => [k, mirror(v)]))
}

/** TypeScript 6.0.2's `TypeFlags`, as `require('typescript').TypeFlags` of that release holds them. */
const TS6_TYPE_FLAGS: Record<string, number> = {
  Any: 1,
  Unknown: 2,
  Undefined: 4,
  Null: 8,
  Void: 16,
  String: 32,
  Number: 64,
  BigInt: 128,
  Boolean: 256,
  ESSymbol: 512,
  StringLiteral: 1024,
  NumberLiteral: 2048,
  BigIntLiteral: 4096,
  BooleanLiteral: 8192,
  UniqueESSymbol: 16384,
  EnumLiteral: 32768,
  Enum: 65536,
  NonPrimitive: 131072,
  Never: 262144,
  TypeParameter: 524288,
  Object: 1048576,
  Index: 2097152,
  TemplateLiteral: 4194304,
  StringMapping: 8388608,
  Substitution: 16777216,
  IndexedAccess: 33554432,
  Conditional: 67108864,
  Union: 134217728,
  Intersection: 268435456,
  Reserved1: 536870912,
  Reserved2: 1073741824,
  Reserved3: -2147483648,
  AnyOrUnknown: 3,
  Nullable: 12,
  Literal: 15360,
  Unit: 97292,
  Freshable: 80896,
  StringOrNumberLiteral: 3072,
  StringOrNumberLiteralOrUnique: 19456,
  DefinitelyFalsy: 15388,
  PossiblyFalsy: 15868,
  Intrinsic: 402431,
  StringLike: 12583968,
  NumberLike: 67648,
  BigIntLike: 4224,
  BooleanLike: 8448,
  EnumLike: 98304,
  ESSymbolLike: 16896,
  VoidLike: 20,
  Primitive: 12713980,
  DefinitelyNonNullable: 13893600,
  DisjointDomains: 12812284,
  UnionOrIntersection: 402653184,
  StructuredType: 403701760,
  TypeVariable: 34078720,
  InstantiableNonPrimitive: 117964800,
  InstantiablePrimitive: 14680064,
  Instantiable: 132644864,
  StructuredOrInstantiable: 536346624,
  ObjectFlagsType: 403963917,
  Simplifiable: 102760448,
  Singleton: 394239,
  Narrowable: 536575971,
  IncludesMask: 416808959,
  IncludesMissingType: 524288,
  IncludesNonWideningType: 2097152,
  IncludesWildcard: 33554432,
  IncludesEmptyObject: 67108864,
  IncludesInstantiable: 16777216,
  IncludesConstrainedTypeVariable: 536870912,
  IncludesError: 1073741824,
  NotPrimitiveUnion: 286523411,
}

const RULES = `import { project, classes, defineCondition, createViolation } from '@nielspeter/eess-ts'
import { TypeFlags, ObjectFlags, SymbolFlags, TypeFormatFlags } from 'ts-morph'

const p = project(PROJECT)

const reads = defineCondition('reads numbered answers', (cs, ctx) =>
  cs.flatMap((c) => [
    ...c.getProperties().map((x) =>
      createViolation(x, x.getName() + ' union=' + String((x.getType().getFlags() & TypeFlags.Union) !== 0), ctx),
    ),
    createViolation(
      c,
      c.getName() +
        ' class=' + String((c.getType().getObjectFlags() & ObjectFlags.Class) !== 0) +
        ' symbol=' + String(c.getSymbol()?.hasFlags(SymbolFlags.Class)) +
        ' flags=' + String(((c.getSymbol()?.getFlags() ?? 0) & SymbolFlags.Class) !== 0) +
        ' text=' + c.getType().getText(undefined, TypeFormatFlags.UseFullyQualifiedType).replace(/import[(]"[^"]*"[)]/, 'import(…)'),
      ctx,
    ),
  ]),
)

export default [classes(p).should().satisfy(reads).rule({ id: 'demo/numbered' })]
`

const SOURCE = 'export class A {\n  u: string | number = 1\n  s = ""\n}\n'

/**
 * A stand-in ts-morph in `modules`: its TypeScript reports `version`, numbers the enums of `tables`
 * by them (the rest as eess-ts's own), and writes `marker` when loaded; its `package.json` names the
 * TypeScript it was built with, as ts-morph's does.
 */
function standIn(
  modules: string,
  version: string,
  tables: Record<string, Table>,
  marker: string,
): void {
  const minor = version.split('.').slice(0, 2).join('.')
  const common = path.join(modules, '@ts-morph', 'common')
  fs.mkdirSync(path.join(common, 'dist'), { recursive: true })
  fs.writeFileSync(
    path.join(common, 'package.json'),
    JSON.stringify({
      name: '@ts-morph/common',
      version: '0.0.0-eess-0734',
      main: 'dist/ts-morph-common.js',
      devDependencies: { typescript: version },
    }),
  )
  const withReverse = (t: Table): string =>
    JSON.stringify(
      Object.fromEntries([
        ...Object.entries(t),
        ...Object.entries(t).map(([k, v]) => [String(v), k]),
      ]),
    )
  const overrides = Object.entries(tables).map(([name, t]) => `${name}: ${withReverse(t)}`)
  fs.writeFileSync(
    path.join(common, 'dist', 'typescript.js'),
    `require('node:fs').writeFileSync(${JSON.stringify(marker)}, '')\n` +
      `module.exports = { ...require(${JSON.stringify(OWN)}), version: ${JSON.stringify(version)}, versionMajorMinor: ${JSON.stringify(minor)}, ${overrides.join(', ')} }\n`,
  )
  fs.writeFileSync(
    path.join(common, 'dist', 'ts-morph-common.js'),
    "module.exports = { ts: require('./typescript.js') }\n",
  )
  const tsMorph = path.join(modules, 'ts-morph')
  fs.mkdirSync(tsMorph, { recursive: true })
  fs.writeFileSync(
    path.join(tsMorph, 'package.json'),
    JSON.stringify({ name: 'ts-morph', version: '0.0.0-eess-0734', main: 'index.cjs' }),
  )
  // The adopter's enums, as its ts-morph exports them: the tables, eess-ts's own where none differs.
  const exported = ['TypeFlags', 'ObjectFlags', 'SymbolFlags', 'TypeFormatFlags'].map(
    (name) => `exports.${name} = ${withReverse(tables[name] ?? own(name))}`,
  )
  fs.writeFileSync(path.join(tsMorph, 'index.cjs'), `${exported.join('\n')}\n`)
}

/**
 * A project with a stand-in ts-morph (see {@link standIn}). `at`: the folder of the project, its rule
 * file and its ts-morph under the root the command runs in; the root gets a ts-morph of `root`'s
 * tables where given (a monorepo whose root and package carry different ts-morphs).
 */
function project(
  version: string,
  tables: Record<string, Table>,
  options: {
    source?: string
    at?: string
    root?: { version: string; tables: Record<string, Table> }
  } = {},
): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-type-flags-'))
  tmpDirs.push(dir)
  const at = path.join(dir, options.at ?? '')
  fs.mkdirSync(path.join(at, 'src'), { recursive: true })
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  if (options.at !== undefined)
    fs.writeFileSync(
      path.join(at, 'package.json'),
      JSON.stringify({ name: 'demo-x', type: 'module' }),
    )
  fs.writeFileSync(
    path.join(at, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.writeFileSync(path.join(at, 'src', 'a.ts'), options.source ?? SOURCE)
  const project = options.at === undefined ? "'tsconfig.json'" : `'${options.at}/tsconfig.json'`
  fs.writeFileSync(path.join(at, 'arch.rules.ts'), RULES.replace('PROJECT', project))
  fs.mkdirSync(path.join(dir, 'node_modules', '@nielspeter'), { recursive: true })
  fs.symlinkSync(PKG, path.join(dir, 'node_modules', '@nielspeter', 'eess-ts'))
  standIn(
    path.join(at, 'node_modules'),
    version,
    tables,
    path.join(dir, 'ts-morph-typescript-loaded'),
  )
  if (options.root !== undefined)
    standIn(
      path.join(dir, 'node_modules'),
      options.root.version,
      options.root.tables,
      path.join(dir, 'root-ts-morph-typescript-loaded'),
    )
  return dir
}

/** The check's messages, sorted, its output and exit, and whether the stand-in ts-morph's TypeScript was loaded. */
function checked(
  dir: string,
  rules = 'arch.rules.ts',
): { messages: string[]; said: string; status: number | null; loaded: boolean } {
  const r = spawnSync(process.execPath, [BIN, 'check', rules, '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
  })
  let messages: string[] = []
  try {
    const report: unknown = JSON.parse(r.stdout)
    const violations =
      typeof report === 'object' &&
      report !== null &&
      'violations' in report &&
      Array.isArray(report.violations)
        ? report.violations
        : []
    messages = violations
      .map((v: unknown) =>
        typeof v === 'object' && v !== null && 'message' in v ? String(v.message) : '',
      )
      .sort()
  } catch (error) {
    void error // deliberate: a run that writes no report is read by its output and exit
  }
  return {
    messages,
    said: r.stdout + r.stderr,
    status: r.status,
    loaded: fs.existsSync(path.join(dir, 'ts-morph-typescript-loaded')),
  }
}

const RIGHT = [
  'A class=true symbol=true flags=true text=import(…).A',
  's union=false',
  'u union=true',
]

/** Every enum the view writes, numbered otherwise than TypeScript 5.9: the stand-in's tables. */
const OTHERWISE: Record<string, Table> = {
  TypeFlags: TS6_TYPE_FLAGS,
  ObjectFlags: mirrored(own('ObjectFlags')),
  SymbolFlags: mirrored(own('SymbolFlags')),
  TypeFormatFlags: mirrored(own('TypeFormatFlags')),
}

afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe("the view's numbers are the adopter ts-morph's (bug 0734)", () => {
  it('a union is a union by the TypeFlags of a ts-morph whose TypeScript numbers them otherwise', () => {
    expect(TS6_TYPE_FLAGS['Union']).not.toBe(own('TypeFlags')['Union'])
    const r = checked(project('6.0.2', OTHERWISE))
    expect(r.messages).toEqual(RIGHT)
    expect(r.loaded).toBe(true)
  })

  it('a ts-morph of the same TypeScript version answers unchanged, its TypeScript never loaded', () => {
    const r = checked(project('5.9.3', OTHERWISE))
    expect(r.messages).not.toEqual(RIGHT)
    const same = checked(project('5.9.3', {}))
    expect(same.messages).toEqual(RIGHT)
    expect(same.loaded).toBe(false)
  })

  it('a flag with no counterpart in the numbering of the adopter ts-morph is refused by name', () => {
    const lacking = Object.fromEntries(
      Object.entries(TS6_TYPE_FLAGS).filter(([k]) => k !== 'Union'),
    )
    const r = checked(project('6.0.2', { ...OTHERWISE, TypeFlags: lacking }))
    expect(r.status).not.toBe(0)
    expect(r.messages).not.toContain('u union=false')
    expect(r.said).toMatch(/TypeFlags\.Union of TypeScript 5\.9\.3 has no counterpart/)
    expect(r.said).toMatch(/Fix: compare by name with the type's named checks/)
  })

  it('aliases that one TypeScript puts on one bit and the other on two are refused by name', () => {
    const split = { ...TS6_TYPE_FLAGS, IncludesMissingType: 1 }
    const r = checked(
      project(
        '6.0.2',
        { ...OTHERWISE, TypeFlags: split },
        {
          source: 'export class B<T> {\n  t!: T\n}\n',
        },
      ),
    )
    expect(r.status).not.toBe(0)
    expect(r.said).toMatch(
      /TypeFlags\.TypeParameter\/IncludesMissingType name one bit in TypeScript 5\.9\.3 and different bits/,
    )
  })

  it("the adopter's ts-morph is the project's, not the working directory's", () => {
    // The command runs at a monorepo's root, whose ts-morph numbers as 5.9 does; the package's own
    // ts-morph, which its rule file imports, numbers as 6.0.2 does.
    const dir = project('6.0.2', OTHERWISE, {
      at: 'packages/x',
      root: { version: '5.9.3', tables: {} },
    })
    const r = checked(dir, 'packages/x/arch.rules.ts')
    expect(r.messages).toEqual(RIGHT)
  })
})
