import { describe, it, expect } from 'vitest'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import path from 'node:path'
import {
  BY_HAND,
  CALLS,
  CHECK,
  FOUND,
  IMPORTS,
  MATCHER,
  PKG,
  PROJECT,
  TYPE,
  called,
  expectRefused,
  flag,
  monorepo,
  ran,
  says,
  tsMorph,
} from '../support/two-ts-morphs.js'

/**
 * Bug 0736, a rule run by `.check()`: eess-ts does not see the file it is in, and compares with every
 * ts-morph this thread has loaded, since a rule can only compare with the constants of a loaded one.
 *
 * Which are loaded is read from `require.cache`. Node keeps a CommonJS module there when `import` loads
 * it too, but does not document it (its ESM chapter says `require.cache` is not used by `import`). Each
 * way a rule is commonly run is therefore run here, in both directions: a Node or a Vitest that stops
 * keeping it there reds the refusals, which would otherwise become silent wrong answers.
 */

const require = createRequire(path.join(PKG, 'package.json'))
const UNION = says(flag('u', 'Union'))
const KIND = says('c.getProperties()[0].getKind() === SyntaxKind.PropertyDeclaration')
const SCRIPT = IMPORTS + PROJECT + UNION + CHECK
/** A package's own rule: the root has 27, and the rule and its project 28. */
const OWN = { root: 27, pkg: 28 } as const
/** A rule in `tools` (27) over a project and a root of 28. */
const TOOLS = { root: 28, pkg: 28, others: { tools: 27 } } as const

describe("a package's own rule is answered, whatever ts-morph the working directory has", () => {
  it('a flag, run from the root', () => {
    const dir = monorepo({ ...OWN, files: { 'packages/x/flag.mjs': SCRIPT } })
    expect(called(dir, 'packages/x/flag.mjs').said).toContain('said true')
  })

  it('a kind, a matcher and a project built by hand, where a tool brought the other to the root', () => {
    // A tool's own ts-morph, hoisted to the root, numbers kinds otherwise.
    const tool = monorepo({
      root: 24,
      pkg: 28,
      files: {
        'packages/x/kind.mjs': IMPORTS + PROJECT + KIND + CHECK,
        'packages/x/eess.mjs': IMPORTS + PROJECT + says(CALLS) + CHECK,
        'packages/x/own.mjs': IMPORTS + PROJECT + MATCHER + CHECK,
        'packages/x/held.mjs': IMPORTS + BY_HAND + TYPE + CHECK,
      },
    })
    expect(called(tool, 'packages/x/kind.mjs').said).toContain('said true')
    expect(called(tool, 'packages/x/eess.mjs').said).toContain('said 2')
    expect(called(tool, 'packages/x/own.mjs').said).toContain('contains a property assignment')
    expect(called(tool, 'packages/x/held.mjs').said).toMatch(FOUND)
  })

  it("a matcher's kinds read outside a rule are the rule's ts-morph's", () => {
    const read = CALLS.replace(`call('x').syntaxKinds`, 'kinds')
    const dir = monorepo({
      root: 28,
      pkg: 24,
      files: {
        'packages/x/check.mjs':
          IMPORTS + PROJECT + `const kinds = call('x').syntaxKinds\n` + says(read) + CHECK,
      },
    })
    expect(called(dir, 'packages/x/check.mjs').said).toContain('said 2')
  })

  it('where NODE_PATH names another ts-morph, as a pnpm command shim does', () => {
    const dir = monorepo({
      pkg: 28,
      others: { '.pnpm': 27 },
      files: { 'packages/x/check.mjs': SCRIPT },
    })
    const env = { NODE_PATH: path.join(dir, '.pnpm/node_modules') }
    expect(ran(dir, ['packages/x/check.mjs'], { env }).said).toContain('said true')
  })

  it('where the rule loads no ts-morph, and compares the answers with each other', () => {
    const read = 'c.getProperties()[0].getKind() === c.getProperties()[1].getKind()'
    const dir = monorepo({
      root: 24,
      pkg: 28,
      files: {
        'packages/x/check.mjs':
          IMPORTS.replace(/^import \{.*'ts-morph'\n/m, '') + PROJECT + says(read) + CHECK,
      },
    })
    expect(called(dir, 'packages/x/check.mjs').said).toContain('said true')
  })

  it('where another thread loaded another ts-morph', () => {
    const dir = monorepo({
      ...OWN,
      files: {
        'packages/x/check.mjs': SCRIPT,
        'main.mjs': `import 'ts-morph'
import { Worker } from 'node:worker_threads'
new Worker(new URL('./packages/x/check.mjs', import.meta.url))
`,
      },
    })
    expect(called(dir, 'main.mjs').said).toContain('said true')
  })

  it('where two copies of one ts-morph version are loaded', () => {
    const dir = monorepo({
      root: 27,
      files: {
        'packages/x/check.mjs': SCRIPT,
        'main.mjs': `import 'ts-morph'\nimport './packages/x/check.mjs'\n`,
      },
    })
    const copy = path.join(dir, 'packages/x/node_modules')
    fs.cpSync(tsMorph(27), path.join(copy, 'ts-morph'), { recursive: true })
    const from27 = createRequire(path.join(tsMorph(27), 'package.json'))
    for (const [name, entry] of [
      ['@ts-morph/common', '@ts-morph/common/package.json'],
      ['code-block-writer', 'code-block-writer'],
    ] as const) {
      const real = from27.resolve(entry)
      fs.mkdirSync(path.dirname(path.join(copy, name)), { recursive: true })
      fs.symlinkSync(real.slice(0, real.lastIndexOf(name) + name.length), path.join(copy, name))
    }
    expect(called(dir, 'main.mjs').said).toContain('said true')
  })

  it('where a file of another package is named as ts-morph names its own', () => {
    const dir = monorepo({
      ...OWN,
      files: {
        'packages/x/check.mjs': `import 'tool'\n` + SCRIPT,
        'node_modules/tool/package.json': JSON.stringify({
          name: 'tool',
          main: 'dist/ts-morph.js',
        }),
        'node_modules/tool/dist/ts-morph.js': 'module.exports = {}\n',
      },
    })
    expect(called(dir, 'packages/x/check.mjs').said).toContain('said true')
  })

  it('where eess-ts itself loaded another ts-morph, for a ts-morph project the rule asked for', () => {
    // The rule's constants are 24's. eess-ts loads the ts-morph beside it (27, or 28 in CI's job),
    // whose kinds are numbered otherwise, and no rule imports it.
    const dir = monorepo({
      pkg: 24,
      others: { 'packages/other': 28 },
      files: {
        'packages/other/tsconfig.json': JSON.stringify({ include: ['src'] }),
        'packages/other/src/b.ts': 'export const b = 1\n',
        'packages/x/check.mjs':
          IMPORTS +
          `const other = project('packages/other/tsconfig.json')
console.log('held ' + other._project.getSourceFiles().length)
` +
          PROJECT +
          KIND +
          CHECK,
      },
    })
    const r = called(dir, 'packages/x/check.mjs')
    expect(r.said).toContain('held 1')
    expect(r.said).toContain('said true')
  })
})

describe("a rule whose ts-morph is neither its project's nor the working directory's is refused", () => {
  it('in a folder of its own, and at the root where the package is the working directory', () => {
    const dir = monorepo({
      ...TOOLS,
      files: {
        'tools/flag.mjs': SCRIPT,
      },
    })
    const r = called(dir, 'tools/flag.mjs')
    expectRefused(r, 'TypeFlags.Union', [27, 28])
    expect(r.said).toMatch(/this process has loaded ts-morph 27\.0\.2/)
    // The root installs none, and the rule's is still the one that is loaded.
    const none = monorepo({ pkg: 28, others: { tools: 27 }, files: { 'tools/flag.mjs': SCRIPT } })
    expectRefused(called(none, 'tools/flag.mjs'), 'TypeFlags.Union', [27, 28])
    // A root rule run from the package's folder, as a refusal once advised.
    const from = monorepo({
      ...OWN,
      files: { 'root.mjs': SCRIPT.replace('packages/x/tsconfig.json', 'tsconfig.json') },
    })
    const inside = ran(from, ['../../root.mjs'], { cwd: 'packages/x' })
    expectRefused(inside, 'TypeFlags.Union', [27, 28])
  })

  it('by a kind, read or given to a matcher', () => {
    const kinds = monorepo({
      root: 28,
      pkg: 28,
      others: { tools: 24 },
      files: {
        'tools/kind.mjs': IMPORTS + PROJECT + KIND + CHECK,
        'tools/own.mjs': IMPORTS + PROJECT + MATCHER + CHECK,
      },
    })
    expectRefused(called(kinds, 'tools/kind.mjs'), 'SyntaxKind.PropertyDeclaration', [24, 28])
    expectRefused(called(kinds, 'tools/own.mjs'), 'SyntaxKind.PropertyAssignment', [24, 28])
  })

  it('a compiler option it has no number for', () => {
    const dir = monorepo({
      ...TOOLS,
      compilerOptions: { target: 'es2025' },
      files: {
        'tools/option.mjs':
          IMPORTS +
          PROJECT +
          says('c.getProject().getCompilerOptions().target === ScriptTarget.Latest') +
          CHECK,
        'packages/x/node_modules/typescript/package.json': JSON.stringify({
          name: 'typescript',
          main: 'index.cjs',
        }),
        'packages/x/node_modules/typescript/index.cjs': `module.exports = require(${JSON.stringify(tsMorph(28))}).ts\n`,
      },
    })
    expectRefused(called(dir, 'tools/option.mjs'), 'the option target (es2025)', [27, 28])
  })

  it('where the constants are imported from `@ts-morph/common` itself', () => {
    const common = createRequire(path.join(tsMorph(27), 'package.json')).resolve('@ts-morph/common')
    const dir = monorepo({
      root: 28,
      pkg: 28,
      files: {
        'check.mjs':
          `import common from ${JSON.stringify(common)}\nconst { TypeFlags } = common.ts\n` +
          IMPORTS.replace(/^import \{.*'ts-morph'\n/m, '') +
          PROJECT +
          UNION +
          CHECK,
      },
    })
    const r = called(dir, 'check.mjs')
    expect(r.said).not.toMatch(/said (true|false)/)
    expect(r.said).toMatch(/this process has loaded @ts-morph\/common 0\.28\.\d+ \(TypeScript 5\.9/)
  })

  it('where two ts-morphs that differ are loaded, whichever the rule imports', () => {
    const dir = monorepo({
      ...OWN,
      files: {
        'packages/x/check.mjs': SCRIPT,
        'main.mjs': `import 'ts-morph'\nimport './packages/x/check.mjs'\n`,
        // The project's own first, and the other after it.
        'packages/x/own.mjs': `import 'ts-morph'\n`,
        'after.mjs': `import './packages/x/own.mjs'\nimport 'ts-morph'\nimport './packages/x/check.mjs'\n`,
      },
    })
    expectRefused(called(dir, 'main.mjs'), 'TypeFlags.Union', [27, 28])
    expectRefused(called(dir, 'after.mjs'), 'TypeFlags.Union', [27, 28])
  })

  it('where the first loaded numbers the value alike, and a later one does not', () => {
    // 24 and 27 number type flags alike, and 27 and 28 kinds.
    const first = (major: number): string => `import './first/${String(major)}.mjs'\n`
    const files = {
      'first/27.mjs': `import 'ts-morph'\n`,
      'tools/flag.mjs': first(27) + SCRIPT,
      'tools/kind.mjs': first(27) + IMPORTS + PROJECT + KIND + CHECK,
      'tools/option.mjs':
        first(27) +
        IMPORTS +
        PROJECT +
        says('c.getProject().getCompilerOptions().target === 11') +
        CHECK,
    }
    const at = (text: string): string => text.replace("'./first", "'../first")
    const layout = (pkg: 24 | 28, tools: 24 | 28): string =>
      monorepo({
        pkg,
        others: { first: 27, tools },
        compilerOptions: { target: pkg === 28 ? 'es2024' : 'es2022' },
        files: Object.fromEntries(Object.entries(files).map(([file, text]) => [file, at(text)])),
      })
    expectRefused(called(layout(24, 28), 'tools/flag.mjs'), 'TypeFlags.', [24, 28])
    const kinds = layout(28, 24)
    expectRefused(called(kinds, 'tools/kind.mjs'), 'SyntaxKind.PropertyDeclaration', [24, 28])
    expectRefused(called(kinds, 'tools/option.mjs'), 'the option target (es2024)', [24, 28])
  })

  it('where a second ts-morph is loaded after the first answers were read', () => {
    const other = `const other = createRequire(path.resolve('tools/x.js'))\n`
    const REQUIRE = `import { createRequire } from 'node:module'\n`
    const dir = monorepo({
      ...TOOLS,
      files: {
        // Between two rules of one synchronous run.
        'rules.mjs':
          REQUIRE +
          IMPORTS +
          PROJECT +
          other +
          `${UNION}try { rule.check() } catch (error) { console.log('first ' + JSON.stringify(error.violations)) }
other('ts-morph')
rule.check()
`,
        // Between two reads outside any rule.
        'reads.mjs':
          REQUIRE +
          IMPORTS +
          PROJECT +
          other +
          `const type = p.getSourceFiles()[0].getClasses()[0].getProperties()[0].getType()
console.log('first said ' + ((type.getFlags() & TypeFlags.Union) !== 0))
await Promise.resolve()
other('ts-morph')
console.log('said ' + ((type.getFlags() & TypeFlags.Union) !== 0))
`,
      },
    })
    // Between a matcher's kinds read outside a rule and a rule with a matcher of one's own.
    const late = monorepo({
      root: 28,
      pkg: 28,
      others: { tools: 24 },
      files: {
        'matcher.mjs':
          REQUIRE +
          IMPORTS.replace('SyntaxKind, ', '') +
          PROJECT +
          other +
          `call('x').syntaxKinds\nconst { SyntaxKind } = other('ts-morph')\n` +
          MATCHER.replace('n.getKind() === SyntaxKind.PropertyAssignment', 'true') +
          CHECK,
      },
    })
    expectRefused(called(late, 'matcher.mjs'), 'SyntaxKind.PropertyAssignment', [24, 28])
    for (const script of ['rules.mjs', 'reads.mjs']) {
      const r = called(dir, script)
      expect(r.said).toMatch(/first .*said true/)
      expect(r.said).not.toContain('said false')
      expect(r.said).toContain('this process has loaded ts-morph 27.0.2')
    }
  })
})

describe('each way a rule is run shows the ts-morph it imports', () => {
  const dynamic = (load: string): string =>
    `;(async () => {
const { TypeFlags } = ${load}
const eess = await import('@nielspeter/eess-ts')
const { project, classes, defineCondition, createViolation } = eess
${PROJECT}${UNION}try { rule.check() } catch (error) { console.log(error.message + JSON.stringify(error.violations)) }
})()
`
  const JITI = JSON.stringify(require.resolve('jiti'))
  const scripts = (at: string): Record<string, string> => ({
    [`${at}/esm.mjs`]: SCRIPT,
    [`${at}/dynamic.mjs`]: dynamic(`await import('ts-morph')`),
    [`${at}/common.cjs`]: dynamic(`require('ts-morph')`),
    [`${at}/typescript.ts`]: SCRIPT,
    [`${at}/jiti.mjs`]: `import { createRequire } from 'node:module'
const { createJiti } = createRequire(import.meta.url)(${JITI})
await createJiti(import.meta.url, { tryNative: false, fsCache: false }).import('./typescript.ts')
`,
    [`${at}/worker.mjs`]: `import { Worker } from 'node:worker_threads'
new Worker(new URL('./esm.mjs', import.meta.url))
`,
  })

  it.each(['esm.mjs', 'dynamic.mjs', 'common.cjs', 'typescript.ts', 'jiti.mjs', 'worker.mjs'])(
    '%s',
    (script) => {
      const own = monorepo({ ...OWN, files: scripts('packages/x') })
      expect(called(own, `packages/x/${script}`).said).toMatch(/said true/)
      const tools = monorepo({ ...TOOLS, files: scripts('tools') })
      const r = called(tools, `tools/${script}`)
      expect(r.said).not.toMatch(/said (true|false)/)
      expect(r.said).toContain('this process has loaded ts-morph 27.0.2')
    },
  )

  /** A Vitest file that writes what its rule said to `said.txt`. */
  const test = `import { it } from 'vitest'
import { appendFileSync } from 'node:fs'
import { basename } from 'node:path'
${IMPORTS}it('rule', () => {
  let said = 'nothing'
  try {
    ${PROJECT}    ${UNION}    rule.check()
  } catch (error) {
    said = error.message + JSON.stringify(error.violations)
  }
  appendFileSync('said.txt', basename(import.meta.url) + ' ' + said.replaceAll('\\n', ' ') + '\\n')
})
`
  const VITEST = path.join(path.dirname(require.resolve('vitest/package.json')), 'vitest.mjs')
  const tested = (dir: string, args: readonly string[]): string => {
    fs.symlinkSync(path.dirname(VITEST), path.join(dir, 'node_modules/vitest'))
    const r = ran(dir, [VITEST, 'run', ...args])
    const at = path.join(dir, 'said.txt')
    return fs.existsSync(at) ? fs.readFileSync(at, 'utf8') : `no test ran: ${r.said}`
  }

  /** Each Vitest set-up, one Vitest a test: a second one in the same test could outlast its time on a busy machine. */
  const POOLS: [string, string][] = [
    ['forks', '--pool=forks'],
    ['threads', '--pool=threads'],
    ['vmThreads', '--pool=vmThreads'],
    ['ts-morph inlined', '--config=inline.config.mjs'],
  ]
  const inline = {
    'inline.config.mjs':
      'export default { test: { server: { deps: { inline: [/ts-morph/] } } } }\n',
  }

  it.each(POOLS)("vitest, %s: a package's own test is answered", (_, option) => {
    const own = monorepo({ ...OWN, files: { 'packages/x/own.test.ts': test, ...inline } })
    expect(tested(own, [option])).toMatch(/^own\.test\.ts .*said true/)
  })

  it.each(POOLS)('vitest, %s: a test whose ts-morph is another is refused', (_, option) => {
    const tools = monorepo({ ...TOOLS, files: { 'tools/tools.test.ts': test, ...inline } })
    const said = tested(tools, [option])
    // Inlined, ts-morph itself is Vitest's copy, and its `@ts-morph/common` is what Node loaded.
    expect(said).toMatch(
      /^tools\.test\.ts .*this process has loaded (ts-morph 27\.0\.2|@ts-morph\/common 0\.28)/,
    )
    expect(said).not.toMatch(/said (true|false)/)
  })

  /** What each of two files, a root one (27) and the package's own (28), says in one Vitest run. */
  const both = (args: readonly string[]): string[] => {
    const files = { 'root.test.ts': test, 'packages/x/own.test.ts': test }
    return tested(monorepo({ ...OWN, files }), ['--no-file-parallelism', ...args])
      .trim()
      .split('\n')
      .map((line) => {
        const file = line.slice(0, line.indexOf(' '))
        const refused = line.includes('this process has loaded') ? 'refused' : line
        return `${file} ${/said (true|false)/.exec(line)?.[0] ?? refused}`
      })
      .sort()
  }

  it('vitest, two files whose ts-morphs differ are each told by its own', () => {
    expect(both([])).toEqual(['own.test.ts said true', 'root.test.ts refused'])
  })

  it('vitest, two files whose ts-morphs differ are never answered wrong in one process', () => {
    // Which file runs first decides whether the other's ts-morph is loaded by then.
    const shared = both(['--no-isolate'])
    expect(shared).toContain('root.test.ts refused')
    expect(shared).toHaveLength(2)
    expect(shared.join()).not.toContain('said false')
  })
})
