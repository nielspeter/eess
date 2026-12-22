import { describe, it, expect, vi } from 'vitest'
import fs from 'node:fs'
import path from 'node:path'
import { inRuleFile, ruleFileNow } from '../../src/native-readers.js'
import {
  BIN,
  BY_HAND,
  CALLS,
  CHECK,
  EXPORT,
  FOUND,
  IMPORTS,
  MATCHER,
  PKG,
  PROJECT,
  TYPE,
  called,
  checked,
  expectRefused,
  flag,
  monorepo,
  ran,
  says,
  tsMorph,
  typeOf,
} from '../support/two-ts-morphs.js'

/**
 * Bug 0736: a rule compares what eess-ts answers with the constants of the ts-morph its file imports,
 * and eess-ts answers in the numbering of the ts-morph the rule's project resolves. Where the two
 * number a value that crosses otherwise, the comparison was wrong in silence; it is refused by name.
 * Which ts-morph a rule outside the command line compares with is `ts-morph-loaded.test.ts`'s.
 *
 * Every ts-morph here is a real one, installed as a devDependency under an alias: 24 (TypeScript 5.6),
 * 27 (5.9) and 28 (6.0). Of the enums the view writes, 24 and 27 differ in `SyntaxKind` (207 of 394
 * kinds), 27 and 28 in `TypeFlags` (64 of 71). Each case drives the BUILT command line, or a script
 * that calls `.check()`, over a monorepo: a root, and `packages/x`, whose `tsconfig.json` is checked.
 */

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
    // What is known is that 27 is loaded, not that the rule compares with it.
    expect(r.said).toMatch(/this process has loaded ts-morph 27\.0\.2/)
    expect(r.said).not.toContain(dir + ' resolves')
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

/** A root rule file that only loads the root's ts-morph: a run that checks it first has both loaded. */
const LOADS_ROOT = `import { TypeFlags } from 'ts-morph'
import { project, classes } from '@nielspeter/eess-ts'
if (TypeFlags === undefined) throw new Error('not loaded')
const p = project('packages/x/tsconfig.json')
export default [classes(p).should().haveNameMatching(/^A/).rule({ id: 'demo/root' })]
`

describe('the rule file as the command line names it (bug 0736)', () => {
  it('is known to another copy of eess-ts, which the rule file imports', () => {
    // A package manager that keeps peers apart installs eess-ts once for each ts-morph: the command
    // line at the root is one copy, and the rule file in the package imports the other.
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'root.rules.ts': LOADS_ROOT,
        'packages/x/x.rules.ts': IMPORTS + PROJECT + says(flag('u', 'Union')) + EXPORT,
      },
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
    const r = ran(dir, [BIN, 'check', 'root.rules.ts', 'packages/x/x.rules.ts'])
    expect(r.said).toContain('said true')
  })

  it('is the file that runs, where one run checks several', () => {
    // Both read the one view eess-ts holds of the file: right for the first, refused for the second.
    const reads = IMPORTS + PROJECT + says('c.getKind() === SyntaxKind.ClassDeclaration') + EXPORT
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: { 'root.rules.ts': reads, 'packages/x/x.rules.ts': reads },
    })
    // In either order: each is compared with its own ts-morph, though the run has loaded both.
    for (const order of [
      ['packages/x/x.rules.ts', 'root.rules.ts'],
      ['root.rules.ts', 'packages/x/x.rules.ts'],
    ]) {
      const r = ran(dir, [BIN, 'check', ...order])
      expect(r.said).toContain('said true')
      expect(r.said).toContain('SyntaxKind.ClassDeclaration as eess-ts numbers it')
      expect(r.said).not.toContain('said false')
    }
  })

  it('is the file a bare check() runs in while it loads', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'root.rules.ts': LOADS_ROOT,
        'packages/x/x.rules.ts':
          IMPORTS + PROJECT + says(flag('u', 'Union')) + CHECK + 'export default []\n',
      },
    })
    const r = ran(dir, [BIN, 'check', 'root.rules.ts', 'packages/x/x.rules.ts'])
    expect(r.said).toContain('said true')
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

  it('is kept apart from an object of another version, which is left as it is', async () => {
    const key = Symbol.for('@nielspeter/eess-ts/readers')
    const ours: unknown = Reflect.get(globalThis, key)
    const theirs = { version: 2, file: '/a.rules.ts', own: new Set() }
    Reflect.set(globalThis, key, theirs)
    vi.resetModules()
    try {
      const readers = await import('../../src/native-readers.js')
      expect(Reflect.get(globalThis, key)).toBe(theirs)
      expect(theirs.file).toBe('/a.rules.ts')
      expect(readers.ruleFileNow()).toBeUndefined()
      const file = path.join(PKG, 'package.json')
      expect(readers.inRuleFile(file, () => readers.ruleFileNow())).toBe(file)
    } finally {
      Reflect.set(globalThis, key, ours)
      vi.resetModules()
    }
  })

  it('is known to baseline and doctor, which run its functions too', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'root.rules.ts': LOADS_ROOT,
        'packages/x/x.rules.ts':
          IMPORTS +
          PROJECT +
          `const rule = classes(p).that().satisfy(eess.definePredicate('union', (c) => ${flag('u', 'Union')})).should().haveNameMatching(/^B/).rule({ id: 'demo/selects' })\n` +
          EXPORT,
      },
    })
    const files = ['root.rules.ts', 'packages/x/x.rules.ts']
    const written = ran(dir, [BIN, 'baseline', ...files, '--output', 'baseline.json'])
    expect(written.said).not.toContain('EessViewError')
    expect(fs.readFileSync(path.join(dir, 'baseline.json'), 'utf8')).toContain(
      '"rule": "that union should have name matching',
    )
    const doctor = ran(dir, [BIN, 'doctor', ...files])
    expect(doctor.said).not.toMatch(/TypeFlags|could not/)
    expect(doctor.status).toBe(0)
  })
})

describe('a ts-morph an import brings into a run of the command line (bug 0736)', () => {
  const UNION = says(flag('u', 'Union'))
  const READS = IMPORTS + PROJECT + UNION + EXPORT
  /** What a refusal says of a ts-morph no rule file of the run resolves. */
  function expectBrought(r: { status: number | null; said: string }, value: string): void {
    expect(r.status).not.toBe(0)
    expect(r.said).not.toMatch(/said (true|false)/)
    expect(r.said).toContain(value)
    expect(r.said).toMatch(
      /this run has loaded ts-morph \d+\S* .*, which no rule file of it resolves/,
    )
    expect(r.said).toMatch(/or check these rules in a run that does not import it/)
  }

  it('a matcher another folder exports, with the kinds of its own ts-morph, is refused', () => {
    // 1.0.3 read it by the working directory's table, which was the matcher's: 24's CallExpression
    // is 28's ElementAccessExpression, and the rule would pass over every call.
    for (const [root, pkg] of [
      [24, 28],
      [28, 24],
    ] as const) {
      const dir = monorepo({
        root,
        pkg,
        files: {
          'shared/matcher.mjs': `import { SyntaxKind } from 'ts-morph'
export const matcher = {
  description: 'a call',
  syntaxKinds: [SyntaxKind.CallExpression],
  matches: (n) => n.getKindName() === 'CallExpression',
}
`,
          'packages/x/x.rules.ts':
            `import { matcher } from '../../shared/matcher.mjs'\n` +
            IMPORTS +
            PROJECT +
            `export default [modules(p).should().satisfy(moduleNotContain(matcher)).rule({ id: 'demo/shared' })]\n`,
        },
      })
      expectBrought(checked(dir, 'packages/x/x.rules.ts'), 'SyntaxKind.CallExpression')
    }
  })

  it('two right rule files of 27 and 28, each with a matcher of its own, are answered in one run', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'root.rules.ts': IMPORTS + PROJECT + MATCHER + EXPORT,
        'packages/x/x.rules.ts': IMPORTS + PROJECT + MATCHER + EXPORT,
      },
    })
    const r = ran(dir, [BIN, 'check', 'root.rules.ts', 'packages/x/x.rules.ts'])
    expect(r.said).toContain('2 of 2 rules failing · 2 violations')
  })

  it('a condition, a preset and the rules of a package with its own ts-morph are refused', () => {
    const condition = `import { TypeFlags } from 'ts-morph'
import { classes, defineCondition, createViolation } from '@nielspeter/eess-ts'
export const says = defineCondition('says', (cs, ctx) =>
  cs.map((c) => createViolation(c, 'said ' + String(${flag('u', 'Union')}), ctx)))
export const preset = (p) => [classes(p).should().satisfy(says).rule({ id: 'demo/preset' })]
`
    const dir = monorepo({
      root: 28,
      pkg: 28,
      others: { 'tools/preset': 27 },
      files: {
        'tools/preset/index.mjs': condition,
        'tools/preset/y.rules.ts': READS,
        'condition.rules.ts':
          `import { says } from './tools/preset/index.mjs'\n` +
          IMPORTS +
          PROJECT +
          `export default [classes(p).should().satisfy(says).rule({ id: 'demo/condition' })]\n`,
        'preset.rules.ts':
          `import { preset } from './tools/preset/index.mjs'\n` +
          IMPORTS +
          PROJECT +
          'export default preset(p)\n',
        'exports.rules.ts': `export { default } from './tools/preset/y.rules.ts'\n`,
      },
    })
    for (const file of ['condition.rules.ts', 'preset.rules.ts', 'exports.rules.ts'])
      expectBrought(checked(dir, file), 'TypeFlags.Union')
  })

  it.each(['check', 'baseline', 'doctor'])(
    'two right rule files with different ts-morphs are answered by one %s, in both orders',
    (command) => {
      const own = (at: string): string =>
        READS.replace('packages/x/tsconfig.json', `${at}/tsconfig.json`)
      const dir = monorepo({
        pkg: 28,
        others: { 'packages/y': 27 },
        files: {
          'packages/y/tsconfig.json': JSON.stringify({
            compilerOptions: { module: 'nodenext', strict: true },
            include: ['src'],
          }),
          'packages/y/src/b.ts': 'export class A {\n  u: string | number = 1\n}\n',
          'packages/x/x.rules.ts': own('packages/x'),
          'packages/y/y.rules.ts': own('packages/y'),
        },
      })
      const files = ['packages/x/x.rules.ts', 'packages/y/y.rules.ts']
      for (const order of [files, [...files].reverse()]) {
        const r = ran(dir, [BIN, command, ...order])
        expect(r.said).not.toMatch(/said false|EessViewError|as eess-ts numbers it/)
        if (command === 'check') expect(r.said).toContain('2 of 2 rules failing · 2 violations')
      }
    },
  )

  it('a file another rule file of the run resolves the ts-morph of is answered before that one loads', () => {
    // `index.mjs` brings 27 with the first file; the second, not yet loaded, is the one that resolves it,
    // and is compared with it in its turn, though nothing more is loaded by then.
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'index.mjs': `import 'ts-morph'\n`,
        'root.rules.ts': READS.replace('demo/says', 'demo/root'),
        'packages/x/x.rules.ts': `import '../../index.mjs'\n` + READS,
      },
    })
    const r = ran(dir, [BIN, 'check', 'packages/x/x.rules.ts', 'root.rules.ts'])
    expect(r.said).toContain('said true')
    expect(r.said).not.toContain('said false')
    expect(r.said).toMatch(/demo\/root.*root\.rules\.ts resolves ts-morph 27/)
  })

  it('a ts-morph a rule loads is seen by the next answer, the file already judged once', () => {
    const dir = monorepo({
      root: 28,
      pkg: 28,
      others: { tools: 27 },
      files: {
        'root.rules.ts':
          `import { createRequire } from 'node:module'\n` +
          IMPORTS +
          PROJECT +
          UNION +
          `const late = classes(p).should().satisfy(
  defineCondition('late', (cs, ctx) => {
    const { TypeFlags } = createRequire(path.resolve('tools/x.js'))('ts-morph')
    return cs.map((c) => createViolation(c, 'late said ' + String(${flag('u', 'Union')}), ctx))
  }),
).rule({ id: 'demo/late' })
export default [rule, late]
`,
      },
    })
    const r = checked(dir, 'root.rules.ts')
    expect(r.said).toContain('said true')
    expect(r.said).not.toContain('late said')
    expect(r.said).toMatch(/this run has loaded ts-morph 27/)
  })

  it('what a config file or eess-ts itself loads is not counted', () => {
    // Both number kinds otherwise than the rule file's 24: the config's 28, and the ts-morph eess-ts
    // loads for `_project`.
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: {
        'eess-ts.config.ts': `import { SyntaxKind } from 'ts-morph'
import { defineConfig } from '@nielspeter/eess-ts'
if (SyntaxKind === undefined) throw new Error('not loaded')
export default defineConfig({ rules: ['packages/x/x.rules.ts'] })
`,
        'other/tsconfig.json': JSON.stringify({ include: ['src'] }),
        'other/src/b.ts': 'export const b = 1\n',
        'packages/x/x.rules.ts':
          IMPORTS +
          `console.error('held ' + project('other/tsconfig.json')._project.getSourceFiles().length)\n` +
          PROJECT +
          says('c.getProperties()[0].getKind() === SyntaxKind.PropertyDeclaration') +
          EXPORT,
      },
    })
    const r = ran(dir, [BIN, 'check'])
    expect(r.said).toContain('held 1')
    expect(r.said).toContain('said true')
  })

  it('a right rule file that imports a tool with its own ts-morph is refused, and both remedies work', () => {
    const rules = (read: string): string =>
      `import 'tool'\n` + IMPORTS + PROJECT + says(read) + EXPORT
    const kind = 'c.getProperties()[0].getKind() === SyntaxKind.PropertyDeclaration'
    const dir = monorepo({
      pkg: 28,
      others: { 'node_modules/tool': 24 },
      files: {
        'node_modules/tool/package.json': JSON.stringify({ name: 'tool', main: 'index.cjs' }),
        'node_modules/tool/index.cjs': `exports.kinds = require('ts-morph').SyntaxKind\n`,
        'packages/x/kind.rules.ts': rules(kind),
        'packages/x/name.rules.ts': rules(
          `c.getProperties()[0].getKindName() === 'PropertyDeclaration'`,
        ),
        'packages/x/alone.rules.ts': rules(kind).replace(`import 'tool'\n`, ''),
      },
    })
    expectBrought(checked(dir, 'packages/x/kind.rules.ts'), 'SyntaxKind.PropertyDeclaration')
    expect(checked(dir, 'packages/x/name.rules.ts').said).toContain('said true')
    expect(checked(dir, 'packages/x/alone.rules.ts').said).toContain('said true')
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

  it('the kinds a matcher of eess-ts names are refused against the constants of another ts-morph', () => {
    const read = `call('String').syntaxKinds.includes(SyntaxKind.CallExpression)`
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: {
        'root.rules.ts': IMPORTS + PROJECT + says(read) + EXPORT,
        'check.mjs': IMPORTS + PROJECT + says(read) + CHECK,
      },
    })
    expectRefused(checked(dir, 'root.rules.ts'), 'SyntaxKind.CallExpression', [24, 28])
    expectRefused(called(dir, 'check.mjs'), 'SyntaxKind.CallExpression', [24, 28])
  })
})

/**
 * Takes the ts-morph that made the project out of the module cache, as a test runner that resets its
 * modules does: eess-ts then cannot find it, and would read the project by the working directory's.
 */
const FORGET = `const { cache } = createRequire(import.meta.url)
for (const file of Object.keys(cache)) if (file.includes('ts-morph')) delete cache[file]
`
const REQUIRE = `import { createRequire } from 'node:module'\n`

describe('a project the caller built by hand (bug 0736)', () => {
  /** Both layouts whose two ts-morphs differ: in their type flags, and in their kinds. */
  const LAYOUTS = [
    { root: 27, pkg: 28 },
    { root: 27, pkg: 24 },
  ] as const

  /** A package's own rule and script, and a root rule over a project the package's file made. */
  const madeByPackage = (layout: (typeof LAYOUTS)[number]): string =>
    monorepo({
      ...layout,
      files: {
        'packages/x/x.rules.ts': IMPORTS + BY_HAND + TYPE + EXPORT,
        'packages/x/check.mjs': IMPORTS + BY_HAND + TYPE + CHECK,
        'packages/x/made.mjs': IMPORTS + BY_HAND.replaceAll('const p =', 'export const p ='),
        'root.rules.ts': IMPORTS + `import { p } from './packages/x/made.mjs'\n` + TYPE + EXPORT,
      },
    })

  it('is read by the ts-morph that made it, whoever runs the rule and whatever file made it', () => {
    const dir = madeByPackage(LAYOUTS[0])
    expect(checked(dir, 'packages/x/x.rules.ts').said).toMatch(FOUND)
    expect(called(dir, 'packages/x/check.mjs').said).toMatch(FOUND)
    expect(checked(dir, 'root.rules.ts').said).toMatch(FOUND)
  })

  it('is read by the ts-morph that made it, where only the kinds of the two differ', () => {
    const dir = madeByPackage(LAYOUTS[1])
    expect(checked(dir, 'packages/x/x.rules.ts').said).toMatch(FOUND)
    expect(called(dir, 'packages/x/check.mjs').said).toMatch(FOUND)
    expect(checked(dir, 'root.rules.ts').said).toMatch(FOUND)
  })

  it('the kinds a matcher names in its rule are those its nodes answer', () => {
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: {
        'packages/x/eess.mjs': IMPORTS + BY_HAND + says(CALLS) + CHECK,
        'packages/x/own.mjs': IMPORTS + BY_HAND + MATCHER + CHECK,
      },
    })
    expect(called(dir, 'packages/x/eess.mjs').said).toContain('said 2')
    expect(called(dir, 'packages/x/own.mjs').said).toContain('contains a property assignment')
  })

  it('is refused by name where the ts-morph that made it cannot be found, and another numbers otherwise', () => {
    const numbers = ['TypeFlags.String 32', 'SyntaxKind.SourceFile 307']
    for (const [i, layout] of LAYOUTS.entries()) {
      const before = REQUIRE + IMPORTS + BY_HAND + FORGET
      const dir = monorepo({
        ...layout,
        files: {
          'packages/x/typed.mjs': before + TYPE + CHECK,
          'packages/x/eess.mjs': before + says(CALLS) + CHECK,
          'packages/x/own.mjs': before + MATCHER + CHECK,
        },
      })
      const refused = (script: string, number: string): void => {
        const r = called(dir, script)
        expect(r.status).not.toBe(0)
        expect(r.said).not.toContain('said 0')
        expect(r.said).toContain(`was made by a TypeScript that numbers ${number}, and eess-ts`)
        expect(r.said).toContain(`reads it with ts-morph ${String(layout.root)}.`)
        expect(r.said).toContain(tsMorph(layout.root))
        expect(r.said).toMatch(/Fix: make the project with that ts-morph/)
      }
      refused('packages/x/typed.mjs', numbers[i] ?? '')
      // A matcher's kinds are numbered by a table, which 27 and 28 share.
      if (i === 1) {
        refused('packages/x/eess.mjs', numbers[i] ?? '')
        refused('packages/x/own.mjs', numbers[i] ?? '')
      }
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

  /** Reads of values 27 and 28 number alike: every kind and symbol flag, an option both know. */
  const ALIKE = [
    'c.getKind() === SyntaxKind.ClassDeclaration && c.getDescendantsOfKind(SyntaxKind.PropertyDeclaration).length === 3',
    'c.getSymbol().hasFlags(SymbolFlags.Class) && (c.getSymbol().getFlags() & SymbolFlags.Class) !== 0',
    'c.getProject().getCompilerOptions().target === ScriptTarget.ES2022',
    // The one type flag of `any`.
    flag('any', 'Any'),
    // A bit no enum of either names is not a difference between them.
    '!c.getSymbol().hasFlags(1 << 30)',
    `${CALLS} === 2`,
  ]

  it('a value ts-morph 27 and 28 number alike', () => {
    const all = ALIKE.map((read) => `(${read})`).join(' && ')
    const dir = monorepo({ root: 27, pkg: 28, files: rules(all) })
    expect(checked(dir, 'root.rules.ts').said).toContain('said true')
    expect(called(dir, 'check.mjs').said).toContain('said true')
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
    // They are that ts-morph's own, numbered as the rule's file imports them; eess-ts finds them by
    // that ts-morph's numbers, and by their kinds' names where it is taken out of the module cache.
    const jsx = `const made2 = new Project({ useInMemoryFileSystem: true })
const file = made2.createSourceFile('/b.tsx', 'export const b = <a><i /></a>')
console.log('jsx ' + eess.collectJsxElements(file).length)
`
    const read = 'c.getKind() === SyntaxKind.ClassDeclaration'
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: {
        'packages/x/check.mjs': IMPORTS + BY_HAND + jsx + says(read) + CHECK,
        'packages/x/forgotten.mjs': REQUIRE + IMPORTS + BY_HAND + FORGET + jsx + says(read) + CHECK,
      },
    })
    for (const script of ['packages/x/check.mjs', 'packages/x/forgotten.mjs']) {
      const r = called(dir, script)
      expect(r.said).toContain('jsx 2')
      expect(r.said).toContain('said true')
    }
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
