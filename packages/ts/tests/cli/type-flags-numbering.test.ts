import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ts } from 'ts-morph'
import { flagsOut, optionsOut } from '../../src/native-typescript.js'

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
/** The ts-morph eess-ts's tests resolve (27, or 28 in CI's \`ts-morph-28\` job). */
const REAL_TS_MORPH = createRequire(path.join(PKG, 'package.json')).resolve('ts-morph')
const REAL_TS_MORPH_MANIFEST = createRequire(path.join(PKG, 'package.json')).resolve(
  'ts-morph/package.json',
)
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

/** Reads a compiler option per rule: \`strict\`, and \`target\` from the node's project and the project's. */
const OPTIONS = `import { project, classes, defineCondition, createViolation } from '@nielspeter/eess-ts'

const p = project(PROJECT)

const strict = defineCondition('reads strict', (cs, ctx) =>
  cs.map((c) => createViolation(c, c.getName() + ' strict=' + String(c.getProject().getCompilerOptions().strict), ctx)),
)
const target = defineCondition('reads target', (cs, ctx) =>
  cs.map((c) =>
    createViolation(
      c,
      c.getName() + ' target=' + String(c.getProject().getCompilerOptions().target) + ' project=' + String(p.getCompilerOptions?.().target),
      ctx,
    ),
  ),
)

export default [
  classes(p).should().satisfy(strict).rule({ id: 'demo/strict' }),
  classes(p).should().satisfy(target).rule({ id: 'demo/target' }),
]
`

const SOURCE = 'export class A {\n  u: string | number = 1\n  s = ""\n}\n'

/** How a stand-in ts-morph numbers, and what it writes when used (see {@link standIn}). */
interface StandIn {
  /** The version its TypeScript reports, and its `@ts-morph/common` names. */
  readonly version: string
  /** The enums its TypeScript numbers otherwise, by name (the rest as eess-ts's own). */
  readonly tables: Record<string, Table>
  /** Written when its TypeScript is loaded; `<marker>-project` when its `Project` makes a project. */
  readonly marker: string
  /** The enums its module exports where they differ from its TypeScript's (an adopter's constant TypeScript has no name for). */
  readonly exported?: Record<string, Table>
  /** JavaScript run on its TypeScript module (`module.exports`) once built, to change what the tables cannot. */
  readonly patch?: string
  /** Leave its TypeScript out (a broken install): `dist/typescript.js` is missing. */
  readonly noTypescript?: boolean
  /** The real ts-morph eess-ts's tests resolve, its `@ts-morph/common` included, with only the marker added. */
  readonly real?: boolean
}

/**
 * A stand-in ts-morph in `modules`: its TypeScript is eess-ts's own under `tables` and `version`; its
 * `package.json` names the TypeScript it was built with, as ts-morph's does; its `Project` is the real
 * ts-morph's, which writes a marker, so which ts-morph made a project shows.
 */
function standIn(modules: string, s: StandIn): void {
  // Loaded only when a project is made: loaded with the stand-in, the real ts-morph would be a second one
  // the run has loaded, and what the two number otherwise would be refused (bug 0736).
  const marked =
    `exports.Project = function (o) {\n` +
    `  require('node:fs').writeFileSync(${JSON.stringify(`${s.marker}-project`)}, '')\n` +
    `  return new (require(${JSON.stringify(REAL_TS_MORPH)}).Project)(o)\n}\n`
  if (s.real === true) {
    const realCommon = createRequire(REAL_TS_MORPH_MANIFEST).resolve(
      '@ts-morph/common/package.json',
    )
    fs.mkdirSync(path.join(modules, '@ts-morph'), { recursive: true })
    fs.symlinkSync(path.dirname(realCommon), path.join(modules, '@ts-morph', 'common'))
    fs.mkdirSync(path.join(modules, 'ts-morph'), { recursive: true })
    fs.writeFileSync(
      path.join(modules, 'ts-morph', 'package.json'),
      JSON.stringify({ name: 'ts-morph', version: '0.0.0-eess-0734', main: 'index.cjs' }),
    )
    fs.writeFileSync(
      path.join(modules, 'ts-morph', 'index.cjs'),
      // Each name written out, so Node's reading of a CommonJS module finds it as a named export.
      `const real = require(${JSON.stringify(REAL_TS_MORPH)})\n` +
        ['TypeFlags', 'ObjectFlags', 'SymbolFlags', 'TypeFormatFlags', 'SyntaxKind', 'ts']
          .map((name) => `exports.${name} = real.${name}\n`)
          .join('') +
        marked,
    )
    return
  }
  const minor = s.version.split('.').slice(0, 2).join('.')
  const common = path.join(modules, '@ts-morph', 'common')
  fs.mkdirSync(path.join(common, 'dist'), { recursive: true })
  fs.writeFileSync(
    path.join(common, 'package.json'),
    JSON.stringify({
      name: '@ts-morph/common',
      version: '0.0.0-eess-0734',
      main: 'dist/ts-morph-common.js',
      devDependencies: { typescript: s.version },
    }),
  )
  const withReverse = (t: Table): string =>
    JSON.stringify(
      Object.fromEntries([
        ...Object.entries(t),
        ...Object.entries(t).map(([k, v]) => [String(v), k]),
      ]),
    )
  const overrides = Object.entries(s.tables).map(([name, t]) => `${name}: ${withReverse(t)}`)
  if (s.noTypescript !== true)
    fs.writeFileSync(
      path.join(common, 'dist', 'typescript.js'),
      `require('node:fs').writeFileSync(${JSON.stringify(s.marker)}, '')
` +
        `module.exports = { ...require(${JSON.stringify(OWN)}), version: ${JSON.stringify(s.version)}, versionMajorMinor: ${JSON.stringify(minor)}, ${overrides.join(', ')} }
` +
        (s.patch ?? ''),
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
    (name) => `exports.${name} = ${withReverse(s.exported?.[name] ?? s.tables[name] ?? own(name))}`,
  )
  fs.writeFileSync(path.join(tsMorph, 'index.cjs'), `${exported.join('\n')}\n${marked}`)
}

/**
 * A project with a stand-in ts-morph (see {@link standIn}) of `version` and `tables`. `at`: the folder of
 * the project, its rule file and its ts-morph under the root the command runs in; the root gets a
 * ts-morph of `root`'s where given (a monorepo whose root and package carry different ts-morphs).
 * `real`: the ts-morph eess-ts's tests resolve, in place of the stand-in.
 */
function project(
  version: string,
  tables: Record<string, Table>,
  options: {
    source?: string
    at?: string
    root?: { version: string; tables: Record<string, Table> }
    rules?: string
    compilerOptions?: Record<string, unknown>
    standIn?: Partial<StandIn>
    real?: boolean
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
    JSON.stringify({
      compilerOptions: { module: 'nodenext', strict: true, ...options.compilerOptions },
      include: ['src'],
    }),
  )
  fs.writeFileSync(path.join(at, 'src', 'a.ts'), options.source ?? SOURCE)
  const project = options.at === undefined ? "'tsconfig.json'" : `'${options.at}/tsconfig.json'`
  fs.writeFileSync(
    path.join(at, 'arch.rules.ts'),
    (options.rules ?? RULES).replace('PROJECT', project),
  )
  fs.mkdirSync(path.join(dir, 'node_modules', '@nielspeter'), { recursive: true })
  fs.symlinkSync(PKG, path.join(dir, 'node_modules', '@nielspeter', 'eess-ts'))
  if (options.real === true) {
    fs.mkdirSync(path.join(at, 'node_modules'), { recursive: true })
    fs.symlinkSync(path.dirname(REAL_TS_MORPH_MANIFEST), path.join(at, 'node_modules', 'ts-morph'))
  } else
    standIn(path.join(at, 'node_modules'), {
      version,
      tables,
      marker: path.join(dir, 'ts-morph-typescript-loaded'),
      ...options.standIn,
    })
  if (options.root !== undefined)
    standIn(path.join(dir, 'node_modules'), {
      ...options.root,
      marker: path.join(dir, 'root-ts-morph-typescript-loaded'),
    })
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
    // The premise (a patch release never renumbers) is the ADR's manual row, not this test's.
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
    expect(r.said).toMatch(
      /TypeFlags\.Union of TypeScript 5\.9\.3 \(the project's checker\) has no counterpart in TypeScript 6\.0\.2 \(your ts-morph\)/,
    )
    expect(r.said).toMatch(/numbers TypeFlags as TypeScript 5\.9\.3 does \(yours carries 6\.0\.2\)/)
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
      /TypeFlags\.TypeParameter\/IncludesMissingType name one bit in TypeScript 5\.9\.3 \(the project's checker\) and different bits/,
    )
  })

  it('aliases split by the adopter numbering are no refusal where the value holds neither', () => {
    const split = { ...TS6_TYPE_FLAGS, IncludesMissingType: 1 }
    const r = checked(project('6.0.2', { ...OTHERWISE, TypeFlags: split }))
    expect(r.messages).toEqual(RIGHT)
  })

  it('two flags that land on one bit of the adopter numbering are refused by name', () => {
    const merged = { ...TS6_TYPE_FLAGS, Number: TS6_TYPE_FLAGS['String'] ?? 0 }
    const r = checked(project('6.0.2', { ...OTHERWISE, TypeFlags: merged }))
    expect(r.status).not.toBe(0)
    expect(r.messages).not.toContain('s union=false')
    expect(r.said).toMatch(
      /TypeFlags\.String of TypeScript 5\.9\.3 \(the project's checker\) shares its bit in TypeScript 6\.0\.2 \(your ts-morph\) with another flag/,
    )
  })

  it('a flag passed in that the TypeScript of the adopter ts-morph has no name for is refused by name', () => {
    const formats = mirrored(own('TypeFormatFlags'))
    const unnamed = Object.fromEntries(
      Object.entries(formats).filter(([k]) => k !== 'UseFullyQualifiedType'),
    )
    const r = checked(
      project(
        '6.0.2',
        { ...OTHERWISE, TypeFormatFlags: unnamed },
        { standIn: { exported: { TypeFormatFlags: formats } } },
      ),
    )
    expect(r.status).not.toBe(0)
    expect(r.said).toMatch(
      /a TypeFormatFlags value of TypeScript 6\.0\.2 \(your ts-morph\) holds a bit \(\d+\) that has no name there/,
    )
  })

  it('aliases passed in are refused naming each TypeScript for what it is', () => {
    const formats = mirrored(own('TypeFormatFlags'))
    const aliased = { ...formats, NoTruncation: formats['UseFullyQualifiedType'] ?? 0 }
    const r = checked(project('6.0.2', { ...OTHERWISE, TypeFormatFlags: aliased }))
    expect(r.status).not.toBe(0)
    expect(r.said).toMatch(
      /TypeFormatFlags\.[\w/]+ name one bit in TypeScript 6\.0\.2 \(your ts-morph\) and different bits in TypeScript 5\.9\.3 \(the project's checker\)/,
    )
    expect(r.said).toMatch(
      /numbers TypeFormatFlags as TypeScript 5\.9\.3 does \(yours carries 6\.0\.2\)/,
    )
  })

  it('a compiler option is answered in the adopter numbering, and one it lacks is refused alone', () => {
    // The stand-in's TypeScript numbers \`target\` 100 past eess-ts's, and has no es2022.
    const patch =
      "module.exports.optionDeclarations = module.exports.optionDeclarations.map((d) => d.name === 'target' ? { ...d, type: new Map([...d.type].filter(([k]) => k !== 'es2022').map(([k, v]) => [k, v + 100])) } : d)\n"
    const es2020 = own('ScriptTarget')['ES2020'] ?? 0
    const translated = checked(
      project(
        '6.0.2',
        {},
        { rules: OPTIONS, compilerOptions: { target: 'es2020' }, standIn: { patch } },
      ),
    )
    expect(translated.messages).toEqual([
      'A strict=true',
      `A target=${String(es2020 + 100)} project=${String(es2020 + 100)}`,
    ])
    const lacking = checked(
      project(
        '6.0.2',
        {},
        { rules: OPTIONS, compilerOptions: { target: 'es2022' }, standIn: { patch } },
      ),
    )
    expect(lacking.status).not.toBe(0)
    expect(lacking.messages).toContain('A strict=true')
    expect(lacking.said).toMatch(
      /the option target \(es2022\) of TypeScript 5\.9\.3 \(the project's checker\) has no counterpart in TypeScript 6\.0\.2 \(your ts-morph\)/,
    )
  })

  it('a union is a union by the TypeFlags of the ts-morph installed beside eess-ts', () => {
    // On ts-morph 27 the same-version path; in CI's ts-morph-28 job, TypeScript 6.0's real
    // renumbering, translated.
    const r = checked(project('', {}, { real: true }))
    expect(r.messages).toEqual(RIGHT)
  })

  it("the ts-morph that makes a project a rule holds is the project's, not the working directory's", () => {
    // The package's ts-morph is the real one (a stand-in's Project would make a program its TypeScript
    // did not number); the root's numbers as 6.0.2 does, and must make nothing.
    const dir = project(
      '',
      {},
      {
        standIn: { real: true },
        at: 'packages/x',
        root: { version: '6.0.2', tables: OTHERWISE },
        rules: RULES.replace(
          'const p = project(PROJECT)',
          'const p = project(PROJECT)\nvoid p._project',
        ),
      },
    )
    const r = checked(dir, 'packages/x/arch.rules.ts')
    expect(r.messages).toEqual(RIGHT)
    expect(fs.existsSync(path.join(dir, 'ts-morph-typescript-loaded-project'))).toBe(true)
    expect(fs.existsSync(path.join(dir, 'root-ts-morph-typescript-loaded-project'))).toBe(false)
  })

  it('a project held inside a condition is read by the TypeScript of the ts-morph that made it', () => {
    // Held inside the condition, the views' type reads go through the checker over that project's
    // program, whose TypeScript must be the one that made it, not the working directory's.
    const dir = project(
      '',
      {},
      {
        standIn: { real: true },
        at: 'packages/x',
        root: { version: '6.0.2', tables: OTHERWISE },
        rules: RULES.replace(
          "defineCondition('reads numbered answers', (cs, ctx) =>\n  cs.flatMap(",
          "defineCondition('reads numbered answers', (cs, ctx) =>\n  void p._project || cs.flatMap(",
        ),
      },
    )
    expect(fs.readFileSync(path.join(dir, 'packages/x/arch.rules.ts'), 'utf8')).toContain(
      'void p._project ||',
    )
    const r = checked(dir, 'packages/x/arch.rules.ts')
    expect(r.messages).toEqual(RIGHT)
    expect(fs.existsSync(path.join(dir, 'ts-morph-typescript-loaded-project'))).toBe(true)
  })

  it("a project that resolves no ts-morph is numbered by the working directory's, as its rule file imports", () => {
    // A tools folder, whose ts-morph numbers as 6.0.2 does, checks an app that installs none.
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-type-flags-'))
    tmpDirs.push(dir)
    const tools = path.join(dir, 'tools')
    const app = path.join(dir, 'app')
    fs.mkdirSync(path.join(app, 'src'), { recursive: true })
    fs.mkdirSync(path.join(tools, 'node_modules', '@nielspeter'), { recursive: true })
    fs.writeFileSync(
      path.join(tools, 'package.json'),
      JSON.stringify({ name: 'tools', type: 'module' }),
    )
    fs.writeFileSync(
      path.join(app, 'tsconfig.json'),
      JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
    )
    fs.writeFileSync(path.join(app, 'src', 'a.ts'), SOURCE)
    fs.writeFileSync(
      path.join(tools, 'arch.rules.ts'),
      RULES.replace('PROJECT', "'../app/tsconfig.json'"),
    )
    fs.symlinkSync(PKG, path.join(tools, 'node_modules', '@nielspeter', 'eess-ts'))
    standIn(path.join(tools, 'node_modules'), {
      version: '6.0.2',
      tables: OTHERWISE,
      marker: path.join(dir, 'ts-morph-typescript-loaded'),
    })
    const r = checked(tools)
    expect(r.messages).toEqual(RIGHT)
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

describe("a value the rule file's ts-morph numbers otherwise is refused (bug 0736)", () => {
  /** `packages/x` numbered as 6.0.2 does, checked by its rule file copied to the root, whose ts-morph numbers as `tables`. */
  const atRoot = (tables: Record<string, Table>, source: string, rules?: string): string => {
    const dir = project('6.0.2', OTHERWISE, {
      at: 'packages/x',
      root: { version: '6.1.0', tables: { ...OTHERWISE, ...tables } },
      source,
      ...(rules === undefined ? {} : { rules }),
    })
    fs.copyFileSync(path.join(dir, 'packages/x/arch.rules.ts'), path.join(dir, 'root.rules.ts'))
    return dir
  }
  const GENERIC = 'export class B<T> {\n  t!: T\n}\n'

  it('an alias the two split, whichever of them split it, and no other value', () => {
    const Own = TS6_TYPE_FLAGS['TypeParameter'] ?? 0
    for (const tables of [
      // The reader's names one of the bit's two names elsewhere.
      { TypeFlags: { ...TS6_TYPE_FLAGS, IncludesMissingType: 1 } },
      // The reader's names the bit with a name the answer's keeps for another.
      { TypeFlags: { ...TS6_TYPE_FLAGS, Never: Own } },
    ]) {
      const r = checked(atRoot(tables, GENERIC), 'root.rules.ts')
      expect(r.status).not.toBe(0)
      expect(r.said).toMatch(/holds the bit 524288, which is TypeFlags\.TypeParameter\//)
      // The stand-ins agree on every bit this file's types hold.
      expect(checked(atRoot(tables, SOURCE), 'root.rules.ts').messages).toEqual(RIGHT)
    }
  })

  it('a flag the rule passes in', () => {
    const reading = (read: string): string =>
      RULES.slice(0, RULES.indexOf('const reads')) +
      `const reads = defineCondition('passes a flag', (cs, ctx) =>
  cs.map((c) => createViolation(c, 'passed=' + String(${read}), ctx)),
)
export default [classes(p).should().satisfy(reads).rule({ id: 'demo/passed' })]
`
    for (const [name, read, flag] of [
      ['SymbolFlags', 'c.getSymbol()?.hasFlags(SymbolFlags.Class)', 'Class'],
      [
        'TypeFormatFlags',
        'c.getType().getText(undefined, TypeFormatFlags.UseFullyQualifiedType).length > 0',
        'UseFullyQualifiedType',
      ],
    ] as const) {
      const source = 'export class A {}\n'
      const alike = checked(atRoot({}, source, reading(read)), 'root.rules.ts')
      expect(alike.messages).toEqual(['passed=true'])
      const apart = checked(atRoot({ [name]: own(name) }, source, reading(read)), 'root.rules.ts')
      expect(apart.status).not.toBe(0)
      expect(apart.messages).not.toContain('passed=false')
      expect(apart.said).toMatch(
        new RegExp(
          `holds the bit \\d+, which is [^;]* ${name}\\.${flag} as ts-morph 0\\.0\\.0-eess-0734 does`,
        ),
      )
    }
  })

  it("a comment's kind", () => {
    const rules = `import { project, classes, defineCondition, createViolation } from '@nielspeter/eess-ts'
const p = project(PROJECT)
const comment = defineCondition('reads a comment', (cs, ctx) =>
  cs.map((c) => createViolation(c, 'comment=' + String(c.getLeadingCommentRanges()[0]?.getKind()), ctx)),
)
export default [classes(p).should().satisfy(comment).rule({ id: 'demo/comment' })]
`
    const kinds = own('SyntaxKind')
    const shifted = Object.fromEntries(Object.entries(kinds).map(([k, v]) => [k, v + 1000]))
    const source = '// one\nexport class A {}\n'
    const alike = checked(atRoot({}, source, rules), 'root.rules.ts')
    expect(alike.messages).toEqual([`comment=${String(kinds['SingleLineCommentTrivia'])}`])
    const apart = checked(atRoot({ SyntaxKind: shifted }, source, rules), 'root.rules.ts')
    expect(apart.status).not.toBe(0)
    expect(apart.said).toMatch(/SyntaxKind\.SingleLineCommentTrivia as eess-ts numbers it/)
  })
})

describe('a numbering that cannot be read is refused, never answered (bug 0734)', () => {
  it('a ts-morph whose TypeScript cannot be loaded refuses each numbered answer through the caller', () => {
    // A version no TypeScript the producer can be (27's 5.9, 28's 6.0) carries, so its TypeScript is loaded.
    const dir = project('9.9.0', {}, { standIn: { noTypescript: true } })
    const anchor = path.join(dir, 'tsconfig.json')
    const refusals: string[] = []
    const refuse = (why: string): never => {
      refusals.push(why)
      throw new Error('refused')
    }
    expect(() => flagsOut({ ts, anchor }, 'TypeFlags', ts.TypeFlags.Union, refuse)).toThrow(
      'refused',
    )
    expect(() => optionsOut({ ts, anchor }, { strict: true }, refuse)).toThrow('refused')
    expect(refusals).toHaveLength(2)
    for (const why of refusals)
      expect(why).toMatch(/the TypeScript your ts-morph numbers enums by cannot be read/)
  })
})
