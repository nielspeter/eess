import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0734: the view is ts-morph-shaped, so a type's flags are answered in the numbering of the
 * TypeScript the adopter's own ts-morph carries, as 1.0.2 answered them (its checker was ts-morph's
 * TypeScript); since bug 0725 the checker is the project's own TypeScript, whose numbers may differ.
 * These drive the BUILT command line over a project on eess-ts's own TypeScript (5.9) with a
 * stand-in ts-morph whose TypeScript numbers `TypeFlags` as TypeScript 6.0.2 does (its table below,
 * read from typescript@6.0.2, where 64 of 71 values differ from 5.9's): the stand-in is eess-ts's
 * own TypeScript under that table, so only the numbering differs. Its TypeScript writes a marker
 * when loaded, so a run that never needs it shows it was never read.
 */

const PKG = path.resolve(import.meta.dirname, '../..')
const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const OWN = createRequire(path.join(PKG, 'package.json')).resolve('typescript')
const tmpDirs: string[] = []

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
import { TypeFlags } from 'ts-morph'

const p = project('tsconfig.json')

const unions = defineCondition('reads type flags', (cs, ctx) =>
  cs.flatMap((c) =>
    c.getProperties().map((x) =>
      createViolation(x, x.getName() + ' union=' + String((x.getType().getFlags() & TypeFlags.Union) !== 0), ctx),
    ),
  ),
)

export default [classes(p).should().satisfy(unions).rule({ id: 'demo/flags' })]
`

/**
 * A project with a stand-in ts-morph whose TypeScript reports `version` and numbers `TypeFlags` by
 * `flags`; its `package.json` names the TypeScript it was built with as ts-morph's does.
 */
function project(version: string, flags: Record<string, number>): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-type-flags-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(
    path.join(dir, 'src', 'a.ts'),
    'export class A {\n  u: string | number = 1\n  s = ""\n}\n',
  )
  fs.writeFileSync(path.join(dir, 'arch.rules.ts'), RULES)
  const modules = path.join(dir, 'node_modules')
  fs.mkdirSync(path.join(modules, '@nielspeter'), { recursive: true })
  fs.symlinkSync(PKG, path.join(modules, '@nielspeter', 'eess-ts'))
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
  const table = JSON.stringify(
    Object.fromEntries([
      ...Object.entries(flags),
      ...Object.entries(flags).map(([k, v]) => [String(v), k]),
    ]),
  )
  fs.writeFileSync(
    path.join(common, 'dist', 'typescript.js'),
    `require('node:fs').writeFileSync(${JSON.stringify(path.join(dir, 'ts-morph-typescript-loaded'))}, '')\n` +
      `module.exports = { ...require(${JSON.stringify(OWN)}), version: ${JSON.stringify(version)}, versionMajorMinor: ${JSON.stringify(minor)}, TypeFlags: ${table} }\n`,
  )
  fs.writeFileSync(
    path.join(common, 'dist', 'ts-morph-common.js'),
    "module.exports = { ts: require('./typescript.js') }\n",
  )
  const tsMorph = path.join(modules, 'ts-morph')
  fs.mkdirSync(tsMorph)
  fs.writeFileSync(
    path.join(tsMorph, 'package.json'),
    JSON.stringify({ name: 'ts-morph', version: '0.0.0-eess-0734', main: 'index.cjs' }),
  )
  // The adopter's TypeFlags, as its ts-morph exports them: the table, not ts-morph's TypeScript.
  fs.writeFileSync(path.join(tsMorph, 'index.cjs'), `exports.TypeFlags = ${table}\n`)
  return dir
}

/** The check's messages, its stderr and exit, and whether the stand-in ts-morph's TypeScript was loaded. */
function checked(dir: string): {
  messages: string[]
  stderr: string
  status: number | null
  loaded: boolean
} {
  const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.ts', '--format', 'json'], {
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
    void error // deliberate: a run that writes no report is read by its stderr and exit
  }
  return {
    messages,
    stderr: r.stderr,
    status: r.status,
    loaded: fs.existsSync(path.join(dir, 'ts-morph-typescript-loaded')),
  }
}

/** TypeScript's own `TypeFlags` (eess-ts's 5.9), as the checker numbers them. */
function ownTypeFlags(): Record<string, number> {
  const ts: unknown = createRequire(path.join(PKG, 'package.json'))('typescript')
  const flags = typeof ts === 'object' && ts !== null && 'TypeFlags' in ts ? ts.TypeFlags : {}
  return Object.fromEntries(
    Object.entries(typeof flags === 'object' && flags !== null ? flags : {}).filter(
      (e): e is [string, number] => typeof e[1] === 'number',
    ),
  )
}

afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe("a type's flags are answered in the adopter's ts-morph's numbering (bug 0734)", () => {
  it('a union is a union by the TypeFlags of a ts-morph whose TypeScript numbers them otherwise', () => {
    expect(TS6_TYPE_FLAGS['Union']).not.toBe(ownTypeFlags()['Union'])
    const r = checked(project('6.0.2', TS6_TYPE_FLAGS))
    expect(r.messages).toEqual(['s union=false', 'u union=true'])
    expect(r.loaded).toBe(true)
  })

  it('a ts-morph of the same TypeScript version answers unchanged, its TypeScript never loaded', () => {
    const r = checked(project('5.9.3', ownTypeFlags()))
    expect(r.messages).toEqual(['s union=false', 'u union=true'])
    expect(r.loaded).toBe(false)
  })

  it('a flag with no counterpart in the numbering of the adopter ts-morph is refused by name', () => {
    const lacking = Object.fromEntries(
      Object.entries(TS6_TYPE_FLAGS).filter(([k]) => k !== 'Union'),
    )
    const r = checked(project('6.0.2', lacking))
    expect(r.status).not.toBe(0)
    expect(r.messages).not.toContain('u union=false')
    expect(r.stderr + r.messages.join('\n')).toMatch(
      /TypeFlags\.Union of TypeScript 5\.9\.3 has no counterpart/,
    )
  })
})
