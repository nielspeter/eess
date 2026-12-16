import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0736: a rule compares what eess-ts answers with the constants of the ts-morph its file imports,
 * and eess-ts answers in the numbering of the ts-morph the rule's project resolves. Where the two
 * number a value that crosses otherwise, the comparison was wrong in silence; it is refused by name.
 *
 * Every ts-morph here is a real one, installed as a devDependency under an alias: 24 (TypeScript 5.6),
 * 27 (5.9) and 28 (6.0). Of the enums the view writes, 24 and 27 differ in `SyntaxKind` (207 of 394
 * kinds), 27 and 28 in `TypeFlags` (64 of 71). Each case drives the BUILT command line, or a script
 * that calls `.check()`, over a monorepo: a root, and `packages/x`, whose `tsconfig.json` is checked.
 */

const PKG = path.resolve(import.meta.dirname, '../..')
const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const require = createRequire(path.join(PKG, 'package.json'))

/** The folder of a real ts-morph, by its major version. */
const tsMorph = (major: 24 | 27 | 28): string =>
  path.dirname(require.resolve(`ts-morph-${String(major)}/package.json`))

const tmpDirs: string[] = []
afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

const SOURCE = `export class A {
  u: string | number = 1
  s = ''
  any: any
}
// a comment
export const o = { k: String(1) }
const text = String(1)
export function f(a = text) {
  return a
}
`

interface Layout {
  /** The ts-morph installed at the root, the working directory. */
  readonly root?: 24 | 27 | 28
  /** The ts-morph installed in `packages/x`. */
  readonly pkg?: 24 | 27 | 28
  /** Files to write, by their path under the root. */
  readonly files: Record<string, string>
  readonly compilerOptions?: Record<string, unknown>
}

/** A monorepo laid out as `l` says, its eess-ts this package's build. */
function monorepo(l: Layout): string {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-numberings-')))
  tmpDirs.push(dir)
  const write = (file: string, text: string): void => {
    fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true })
    fs.writeFileSync(path.join(dir, file), text)
  }
  const link = (target: string, at: string): void => {
    fs.mkdirSync(path.dirname(path.join(dir, at)), { recursive: true })
    fs.symlinkSync(target, path.join(dir, at))
  }
  write('package.json', JSON.stringify({ name: 'demo', type: 'module' }))
  write('packages/x/package.json', JSON.stringify({ name: 'demo-x', type: 'module' }))
  write(
    'packages/x/tsconfig.json',
    JSON.stringify({
      compilerOptions: { module: 'nodenext', strict: true, target: 'es2022', ...l.compilerOptions },
      include: ['src'],
    }),
  )
  write('packages/x/src/a.ts', SOURCE)
  link(PKG, 'node_modules/@nielspeter/eess-ts')
  if (l.root !== undefined) link(tsMorph(l.root), 'node_modules/ts-morph')
  if (l.pkg !== undefined) link(tsMorph(l.pkg), 'packages/x/node_modules/ts-morph')
  for (const [file, text] of Object.entries(l.files)) write(file, text)
  return dir
}

interface Ran {
  readonly status: number | null
  readonly said: string
}
function ran(dir: string, args: readonly string[]): Ran {
  const r = spawnSync(process.execPath, args, {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
  })
  return { status: r.status, said: r.stdout + r.stderr }
}
/** `eess-ts check <rules>`, run at the root. */
const checked = (dir: string, rules: string): Ran => ran(dir, [BIN, 'check', rules])
/** `node <script>`, run at the root: a programmatic `.check()`, whose rule file eess-ts cannot see. */
const called = (dir: string, script: string): Ran => ran(dir, [script])

const IMPORTS = `import * as eess from '@nielspeter/eess-ts'
import { SyntaxKind, SymbolFlags, TypeFlags, ScriptTarget, Project } from 'ts-morph'
import path from 'node:path'
const { project, classes, functions, modules, call, defineCondition, createViolation, isString, moduleNotContain } = eess
`
const PROJECT = `const p = project('packages/x/tsconfig.json')\n`
/** A project built by hand, with the ts-morph the file imports. */
const BY_HAND = `const tsConfigPath = path.resolve('packages/x/tsconfig.json')
const made = new Project({ tsConfigFilePath: tsConfigPath })
const p = { tsConfigPath, _project: made, getSourceFiles: () => made.getSourceFiles() }
`
/** A rule over the class `A` (`c`), which says what `read` gives. */
const says = (read: string): string => `const rule = classes(p).should().satisfy(
  defineCondition('says', (cs, ctx) => cs.map((c) => createViolation(c, 'said ' + String(${read}), ctx))),
).rule({ id: 'demo/says' })
`
const EXPORT = 'export default [rule]\n'
const CHECK = 'rule.check()\n'

/** The type of a property of `A`. */
const typeOf = (name: string): string =>
  `c.getProperties().find((x) => x.getName() === '${name}').getType()`
/** The flags of a property's type against the imported `TypeFlags`. */
const flag = (name: string, type: string): string =>
  `(${typeOf(name)}.getFlags() & TypeFlags.${type}) !== 0`

/** What a refusal says: the value by name, both ts-morphs by version and folder, and the remedy. */
function expectRefused(r: Ran, value: string, majors: readonly (24 | 27 | 28)[]): void {
  expect(r.status).not.toBe(0)
  expect(r.said).not.toMatch(/said (true|false)/)
  expect(r.said).toContain(value)
  for (const major of majors) {
    expect(r.said).toContain(`ts-morph ${String(major)}.`)
    expect(r.said).toContain(tsMorph(major))
  }
  expect(r.said).toMatch(/Fix: install one ts-morph version for both, or compare by name/)
}

describe('a rule file whose ts-morph numbers a value otherwise than its project (bug 0736)', () => {
  it('a type flag read by a rule file at the root is refused by name', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: { 'root.rules.ts': IMPORTS + PROJECT + says(flag('u', 'Union')) + EXPORT },
    })
    const r = checked(dir, 'root.rules.ts')
    expectRefused(r, 'TypeFlags.Union', [27, 28])
    expect(r.said).toContain(path.join(dir, 'root.rules.ts'))
  })

  it('a type flag read by a script that calls check() at the root is refused by name', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: { 'check.mjs': IMPORTS + PROJECT + says(flag('u', 'Union')) + CHECK },
    })
    const r = called(dir, 'check.mjs')
    expectRefused(r, 'TypeFlags.Union', [27, 28])
    expect(r.said).toMatch(/cannot see which ts-morph a rule run outside its command line imports/)
  })

  it('a kind read, searched or passed by a rule file at the root is refused by name', () => {
    const reads = [
      'c.getProperties()[0].getKind() === SyntaxKind.PropertyDeclaration',
      'c.getDescendantsOfKind(SyntaxKind.PropertyDeclaration).length > 0',
      'c.isKind(SyntaxKind.ClassDeclaration)',
      'c.getFirstAncestorByKind(SyntaxKind.SourceFile) !== undefined',
    ]
    for (const read of reads) {
      const dir = monorepo({
        root: 24,
        pkg: 28,
        files: { 'root.rules.ts': IMPORTS + PROJECT + says(read) + EXPORT },
      })
      expectRefused(checked(dir, 'root.rules.ts'), 'SyntaxKind.', [24, 28])
    }
  })

  it('a compiler option the ts-morph of the rule file has no number for is refused alone', () => {
    const rules = (read: string): string =>
      IMPORTS +
      PROJECT +
      says(`c.getProject().getCompilerOptions().${read}`) +
      says(`p.getCompilerOptions().${read}`).replace('const rule ', 'const second ') +
      'export default [rule, second]\n'
    // TypeScript 5.9 has no es2025, so the project brings the TypeScript 6.0 its ts-morph carries.
    const dir = monorepo({
      root: 27,
      pkg: 28,
      compilerOptions: { target: 'es2025' },
      files: {
        'target.rules.ts': rules('target === ScriptTarget.Latest'),
        'strict.rules.ts': rules('strict'),
        'packages/x/node_modules/typescript/package.json': JSON.stringify({
          name: 'typescript',
          main: 'index.cjs',
        }),
        'packages/x/node_modules/typescript/index.cjs': `module.exports = require(${JSON.stringify(tsMorph(28))}).ts\n`,
      },
    })
    const refused = checked(dir, 'target.rules.ts')
    expectRefused(refused, 'the option target (es2025)', [27, 28])
    const strict = checked(dir, 'strict.rules.ts')
    expect(strict.said.match(/said true/g)).toHaveLength(2)
  })
})

/** A matcher the adopter wrote, by the kind of a property assignment as its ts-morph numbers it. */
const MATCHER = `const matcher = {
  description: 'a property assignment',
  syntaxKinds: [SyntaxKind.PropertyAssignment],
  matches: (n) => n.getKind() === SyntaxKind.PropertyAssignment,
}
const rule = modules(p).should().satisfy(moduleNotContain(matcher)).rule({ id: 'demo/matcher' })
`
/** How many nodes of the file have a kind eess-ts's own matcher names. */
const CALLS = `c.getSourceFile().getDescendants().filter((n) => call('x').syntaxKinds.includes(n.getKind())).length`

describe("a matcher's kinds and the view's kinds are of one table (bug 0736)", () => {
  it('a hand-written matcher finds its nodes whatever ts-morph the working directory has', () => {
    // The kind a matcher names was read by the working directory's table: 24's number of one kind is
    // another kind's in 28, which the engine knows or not.
    for (const [root, pkg] of [
      [24, 28],
      [28, 24],
    ] as const) {
      const dir = monorepo({
        root,
        pkg,
        files: { 'packages/x/x.rules.ts': IMPORTS + PROJECT + MATCHER + EXPORT },
      })
      expect(checked(dir, 'packages/x/x.rules.ts').said).toContain('contains a property assignment')
    }
  })

  it('a hand-written matcher of kinds its project numbers otherwise is refused by name', () => {
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: {
        'root.rules.ts': IMPORTS + PROJECT + MATCHER + EXPORT,
        'check.mjs': IMPORTS + PROJECT + MATCHER + CHECK,
      },
    })
    expectRefused(checked(dir, 'root.rules.ts'), 'SyntaxKind.', [24, 28])
    expectRefused(called(dir, 'check.mjs'), 'SyntaxKind.', [24, 28])
  })

  it('the kinds a matcher of eess-ts names are the kinds the nodes answer', () => {
    const outside = `const kinds = call('x').syntaxKinds\n`
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: {
        'packages/x/in.rules.ts': IMPORTS + PROJECT + says(CALLS) + EXPORT,
        'packages/x/out.rules.ts':
          IMPORTS +
          PROJECT +
          outside +
          says(CALLS.replace(`call('x').syntaxKinds`, 'kinds')) +
          EXPORT,
      },
    })
    // `String(1)`, twice.
    expect(checked(dir, 'packages/x/in.rules.ts').said).toContain('said 2')
    expect(checked(dir, 'packages/x/out.rules.ts').said).toContain('said 2')
  })
})

/** `f`'s parameter is a `string` only TypeScript's checker can say: its default is another constant's type. */
const TYPE = `const rule = functions(p).should().notAcceptParameterOfType(isString()).rule({ id: 'demo/type' })\n`
const FOUND = /f parameter "a" has type "string"/

describe('a project the caller built by hand (bug 0736)', () => {
  it('is read by the ts-morph of the rule file, whatever ts-morph the working directory has', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: { 'packages/x/x.rules.ts': IMPORTS + BY_HAND + TYPE + EXPORT },
    })
    expect(checked(dir, 'packages/x/x.rules.ts').said).toMatch(FOUND)
  })

  it('is refused by name where the ts-morph that made it is not the one eess-ts would read it by', () => {
    // A script's ts-morph, which eess-ts cannot see; and a rule file whose project another file made.
    const helper = BY_HAND.replaceAll('const p =', 'export const p =')
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'packages/x/check.mjs': IMPORTS + BY_HAND + TYPE + CHECK,
        'packages/x/made.mjs': IMPORTS + helper,
        'root.rules.ts': IMPORTS + `import { p } from './packages/x/made.mjs'\n` + TYPE + EXPORT,
      },
    })
    for (const r of [called(dir, 'packages/x/check.mjs'), checked(dir, 'root.rules.ts')]) {
      expect(r.status).not.toBe(0)
      expect(r.said).not.toMatch(/0 failing/)
      expect(r.said).toMatch(
        /was made by a TypeScript that numbers TypeFlags\.String 32, and eess-ts reads it with ts-morph 27\.0\.2 \(TypeScript 5\.9, [^)]*\), which numbers it 4/,
      )
      expect(r.said).toContain(tsMorph(27))
      expect(r.said).toMatch(/Fix: make the project with that ts-morph/)
    }
  })

  it('is refused by name where only the kinds of the two differ', () => {
    const dir = monorepo({
      root: 27,
      pkg: 24,
      files: { 'packages/x/check.mjs': IMPORTS + BY_HAND + TYPE + CHECK },
    })
    const r = called(dir, 'packages/x/check.mjs')
    expect(r.status).not.toBe(0)
    expect(r.said).toMatch(/numbers SyntaxKind\.SourceFile 307, and eess-ts reads it with/)
  })

  it('the kinds a matcher names in its rule are refused where its nodes are numbered otherwise', () => {
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: {
        'packages/x/eess.mjs': IMPORTS + BY_HAND + says(CALLS) + CHECK,
        'packages/x/own.mjs': IMPORTS + BY_HAND + MATCHER + CHECK,
      },
    })
    for (const script of ['packages/x/eess.mjs', 'packages/x/own.mjs']) {
      const r = called(dir, script)
      expect(r.status).not.toBe(0)
      expect(r.said).not.toContain('said 0')
      expect(r.said).toMatch(/numbers SyntaxKind\.SourceFile 307, and eess-ts reads it with/)
    }
  })
})

describe('what is not refused (bug 0736)', () => {
  const rules = (read: string): Record<string, string> => ({
    'root.rules.ts': IMPORTS + PROJECT + says(read) + EXPORT,
    'check.mjs': IMPORTS + PROJECT + says(read) + CHECK,
    'packages/x/x.rules.ts': IMPORTS + PROJECT + says(read) + EXPORT,
  })
  const NUMBERED = `${flag('u', 'Union')} && c.getKind() === SyntaxKind.ClassDeclaration`

  it('one ts-morph, at the root or in the package', () => {
    const hoisted = monorepo({ root: 28, files: rules(NUMBERED) })
    expect(checked(hoisted, 'root.rules.ts').said).toContain('said true')
    expect(called(hoisted, 'check.mjs').said).toContain('said true')
    expect(checked(hoisted, 'packages/x/x.rules.ts').said).toContain('said true')
    // Installed twice, at one version.
    const twice = monorepo({ root: 28, pkg: 28, files: rules(NUMBERED) })
    expect(checked(twice, 'root.rules.ts').said).toContain('said true')
  })

  it("a rule file beside its project's ts-morph, run where another is installed", () => {
    const dir = monorepo({ root: 27, pkg: 28, files: rules(NUMBERED) })
    expect(checked(dir, 'packages/x/x.rules.ts').said).toContain('said true')
  })

  it('a value ts-morph 27 and 28 number alike', () => {
    const reads = [
      // Every kind, every symbol flag, an option both know, and the one type flag of `any`.
      'c.getKind() === SyntaxKind.ClassDeclaration && c.getDescendantsOfKind(SyntaxKind.PropertyDeclaration).length === 3',
      'c.getSymbol().hasFlags(SymbolFlags.Class) && (c.getSymbol().getFlags() & SymbolFlags.Class) !== 0',
      'c.getProject().getCompilerOptions().target === ScriptTarget.ES2022',
      flag('any', 'Any'),
      `${CALLS} === 2`,
    ]
    for (const read of reads) {
      const dir = monorepo({ root: 27, pkg: 28, files: rules(read) })
      expect(checked(dir, 'root.rules.ts').said).toContain('said true')
    }
    expect(
      called(monorepo({ root: 27, pkg: 28, files: rules(reads[0] ?? '') }), 'check.mjs').said,
    ).toContain('said true')
  })

  it('a kind ts-morph 24 and 28 number alike, beside kinds they do not', () => {
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: rules(
        'c.getDescendantsOfKind(SyntaxKind.Identifier).length > 0 && c.getFirstAncestorByKind(SyntaxKind.Identifier) === undefined',
      ),
    })
    expect(checked(dir, 'root.rules.ts').said).toContain('said true')
  })

  it('a named check, and a rule that reads no numbered value', () => {
    const type = typeOf('u')
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: {
        'root.rules.ts':
          IMPORTS +
          PROJECT +
          says(
            `${type}.isUnion() && ${type}.getText() === 'string | number' && c.getKindName() === 'ClassDeclaration'`,
          ) +
          TYPE.replace('const rule', 'const typed') +
          `const named = classes(p).should().haveNameMatching(/^B/).rule({ id: 'demo/named' })\n` +
          'export default [rule, typed, named]\n',
      },
    })
    const r = checked(dir, 'root.rules.ts')
    expect(r.said).toContain('said true')
    expect(r.said).toMatch(FOUND)
    expect(r.said).toContain('3 of 3 rules failing · 3 violations')
  })
})
