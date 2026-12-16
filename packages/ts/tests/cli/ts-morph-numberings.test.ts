import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { inRuleFile, ruleFileNow } from '../../src/native-typescript.js'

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
      'c.asKind(SyntaxKind.ClassDeclaration) !== undefined',
      'c.asKindOrThrow(SyntaxKind.ClassDeclaration) !== undefined',
      'c.getParentIfKind(SyntaxKind.SourceFile) !== undefined',
      'c.getFirstDescendantByKind(SyntaxKind.PropertyDeclaration) !== undefined',
      'c.getChildrenOfKind(SyntaxKind.SyntaxList).length > 0',
      'c.getProperties()[0].getInitializerIfKind(SyntaxKind.CallExpression) === undefined',
    ]
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: {
        'root.rules.ts':
          IMPORTS +
          PROJECT +
          reads
            .map((read, i) =>
              says(read)
                .replace('const rule ', `const rule${String(i)} `)
                .replace('demo/says', `demo/says-${String(i)}`),
            )
            .join('') +
          `export default [${reads.map((_, i) => `rule${String(i)}`).join(', ')}]\n`,
      },
    })
    const r = checked(dir, 'root.rules.ts')
    expectRefused(r, 'SyntaxKind.', [24, 28])
    for (const i of reads.keys())
      expect(r.said).toMatch(
        new RegExp(
          `demo/says-${String(i)}"[^\\n]*the kind \\d+ is SyntaxKind\\.\\w+ as eess-ts numbers it`,
        ),
      )
  })

  it('a compiler option the ts-morph of the rule file has no number for is refused alone', () => {
    const rules = (read: string): string =>
      IMPORTS +
      PROJECT +
      says(`'of the node: ' + String(c.getProject().getCompilerOptions().${read})`) +
      says(`'of the project: ' + String(p.getCompilerOptions().${read})`).replace(
        'const rule ',
        'const second ',
      ) +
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
    expect(refused.said).not.toMatch(/said of the (node|project)/)
    const strict = checked(dir, 'strict.rules.ts')
    expect(strict.said).toContain('said of the node: true')
    expect(strict.said).toContain('said of the project: true')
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

describe('the rule file as the command line names it (bug 0736)', () => {
  it('is known to another copy of eess-ts, which the rule file imports', () => {
    // A package manager that keeps peers apart installs eess-ts once for each ts-morph: the command
    // line at the root is one copy, and the rule file in the package imports the other.
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: { 'packages/x/x.rules.ts': IMPORTS + PROJECT + says(flag('u', 'Union')) + EXPORT },
    })
    const modules = path.join(dir, 'packages/x/node_modules')
    const copy = path.join(modules, '@nielspeter/eess-ts')
    fs.mkdirSync(copy, { recursive: true })
    fs.cpSync(path.join(PKG, 'dist'), path.join(copy, 'dist'), { recursive: true })
    fs.copyFileSync(path.join(PKG, 'package.json'), path.join(copy, 'package.json'))
    for (const name of ['@nielspeter/eess', 'jiti', 'typescript']) {
      const real = fs.realpathSync(path.join(PKG, '../../node_modules', name))
      fs.symlinkSync(real, path.join(modules, name))
    }
    expect(checked(dir, 'packages/x/x.rules.ts').said).toContain('said true')
  })

  it('is the file that runs, where one run checks several', () => {
    // Both read the one view eess-ts holds of the file: right for the first, refused for the second.
    const reads = IMPORTS + PROJECT + says('c.getKind() === SyntaxKind.ClassDeclaration') + EXPORT
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: { 'root.rules.ts': reads, 'packages/x/x.rules.ts': reads },
    })
    const r = ran(dir, [BIN, 'check', 'packages/x/x.rules.ts', 'root.rules.ts'])
    expect(r.said.match(/said true/g)).toHaveLength(1)
    expect(r.said).toContain('SyntaxKind.ClassDeclaration as eess-ts numbers it')
    expect(r.said).not.toContain('said false')
  })

  it('is the file a bare check() runs in while it loads', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'packages/x/x.rules.ts':
          IMPORTS + PROJECT + says(flag('u', 'Union')) + CHECK + 'export default []\n',
      },
    })
    expect(checked(dir, 'packages/x/x.rules.ts').said).toContain('said true')
  })

  it('is read where it is, not where a link to it is', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: { 'packages/x/x.rules.ts': IMPORTS + PROJECT + says(flag('u', 'Union')) + EXPORT },
    })
    fs.symlinkSync('packages/x/x.rules.ts', path.join(dir, 'linked.rules.ts'))
    expect(checked(dir, 'linked.rules.ts').said).toContain('said true')
  })

  it('is forgotten when its rules have run, and the file around it is back', () => {
    const outer = path.join(PKG, 'package.json')
    const inner = path.join(PKG, 'tsconfig.json')
    expect(ruleFileNow()).toBeUndefined()
    inRuleFile(outer, () => {
      expect(() =>
        inRuleFile(inner, () => {
          expect(ruleFileNow()).toBe(inner)
          throw new Error('a rule threw')
        }),
      ).toThrow('a rule threw')
      expect(ruleFileNow()).toBe(outer)
    })
    expect(ruleFileNow()).toBeUndefined()
  })

  it('is known to baseline and doctor, which run its functions too', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'packages/x/x.rules.ts':
          IMPORTS +
          PROJECT +
          `const rule = classes(p).that().satisfy(eess.definePredicate('union', (c) => ${flag('u', 'Union')})).should().haveNameMatching(/^B/).rule({ id: 'demo/selects' })\n` +
          EXPORT,
      },
    })
    const file = 'packages/x/x.rules.ts'
    const written = ran(dir, [BIN, 'baseline', file, '--output', 'baseline.json'])
    expect(written.said).not.toContain('EessViewError')
    expect(fs.readFileSync(path.join(dir, 'baseline.json'), 'utf8')).toContain(
      '"rule": "that union should have name matching',
    )
    const doctor = ran(dir, [BIN, 'doctor', file])
    expect(doctor.said).not.toMatch(/TypeFlags|could not/)
    expect(doctor.status).toBe(0)
  })
})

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
      // A bit no enum of either names is not a difference between them.
      '!c.getSymbol().hasFlags(1 << 30)',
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
        'c.getDescendantsOfKind(SyntaxKind.Identifier).length > 0 && c.getFirstAncestorByKind(SyntaxKind.Identifier) === undefined && c.getDescendantsOfKind(SyntaxKind.OfKeyword).length === 0',
      ),
    })
    expect(checked(dir, 'root.rules.ts').said).toContain('said true')
  })

  it('a package checked from a root that installs no ts-morph', () => {
    // The package's ts-morph is the only one there is; what a matcher of eess-ts names is its too.
    const read = `c.getKind() === SyntaxKind.ClassDeclaration && ${CALLS} === 2`
    const dir = monorepo({
      pkg: 24,
      files: { 'packages/x/check.mjs': IMPORTS + PROJECT + says(read) + CHECK },
    })
    expect(called(dir, 'packages/x/check.mjs').said).toContain('said true')
  })

  it("the caller's own nodes, of a project built by hand with another ts-morph", () => {
    // They are that ts-morph's own, numbered as the rule's file imports them; eess-ts finds them by name.
    const jsx = `const made2 = new Project({ useInMemoryFileSystem: true })
const file = made2.createSourceFile('/b.tsx', 'export const b = <a><i /></a>')
console.log('jsx ' + eess.collectJsxElements(file).length)
`
    const read = 'c.getKind() === SyntaxKind.ClassDeclaration'
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: { 'packages/x/check.mjs': IMPORTS + BY_HAND + jsx + says(read) + CHECK },
    })
    const r = called(dir, 'packages/x/check.mjs')
    expect(r.said).toContain('jsx 2')
    expect(r.said).toContain('said true')
  })

  it('two installs of one ts-morph version, the TypeScript of the second never read', () => {
    const dir = monorepo({
      pkg: 28,
      files: {
        ...rules(NUMBERED),
        'flag.rules.ts': IMPORTS + PROJECT + says(flag('u', 'Union')) + EXPORT,
      },
    })
    // The root's: ts-morph 28 as its manifest says, whose TypeScript is not there to be read.
    const at = path.join(dir, 'node_modules/ts-morph')
    const common = path.join(dir, 'node_modules/@ts-morph/common')
    fs.mkdirSync(at)
    fs.mkdirSync(common, { recursive: true })
    for (const file of ['package.json', 'index.cjs'])
      fs.writeFileSync(
        path.join(at, file),
        file === 'package.json'
          ? JSON.stringify({ name: 'ts-morph', version: '28.0.0', main: 'index.cjs' })
          : `const real = require(${JSON.stringify(tsMorph(28))})\n` +
              ['SyntaxKind', 'SymbolFlags', 'TypeFlags', 'ScriptTarget', 'Project']
                .map((name) => `exports.${name} = real.${name}\n`)
                .join(''),
      )
    const manifest = (typescript: string): void =>
      fs.writeFileSync(
        path.join(common, 'package.json'),
        JSON.stringify({ name: '@ts-morph/common', devDependencies: { typescript } }),
      )
    manifest('6.0.2')
    expect(checked(dir, 'root.rules.ts').said).toContain('said true')
    // Of another version, what cannot be read is refused, a kind and a flag alike, not passed over.
    manifest('6.1.0')
    for (const file of ['root.rules.ts', 'flag.rules.ts']) {
      const refused = checked(dir, file)
      expect(refused.said).not.toMatch(/said (true|false)/)
      expect(refused.said).toMatch(/cannot be loaded/)
    }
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
