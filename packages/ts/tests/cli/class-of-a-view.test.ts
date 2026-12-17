import { describe, it, expect } from 'vitest'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import {
  CHECK,
  EXPORT,
  PKG,
  PROJECT,
  called,
  checked,
  monorepo,
  ran,
  secondInstall,
  tsMorph,
  type Ran,
} from '../support/two-ts-morphs.js'
import { EVERY_KIND, EVERY_KIND_OPTIONS } from '../support/every-kind.js'

/**
 * Bug 0748, ADR-025 clause 6: a rule that selects by `node instanceof ClassDeclaration` or
 * `node.constructor` is answered with the class of the ts-morph it imports. Each was false for every
 * view, so the rule passed over what it forbids. Every case drives the BUILT command line, or a script
 * that calls `.check()`, over real ts-morphs. `tests/core/view-members.test.ts` holds that no member of
 * the view became ts-morph's with it.
 */

/** As a rule imports eess-ts; the classes it compares with come from `ts-morph`, or not at all. */
const EESS = `import path from 'node:path'
import { project, classes, defineCondition, createViolation } from '@nielspeter/eess-ts'
`
const CLASSES = `import { ClassDeclaration, CommentRange, Project, Symbol as TsSymbol, SyntaxKind, Type, TypeParameter } from 'ts-morph'
`
const IMPORTS = EESS + CLASSES
/** A rule over the class `A` (`c`), which says what `read` gives. */
const says = (read: string): string => `const rule = classes(p).should().satisfy(
  defineCondition('says', (cs, ctx) => cs.map((c) => createViolation(c, 'said ' + JSON.stringify(${read}) + ' end', ctx))),
).rule({ id: 'demo/says' })
`
const IS_CLASS = says('c instanceof ClassDeclaration')
/** What the rule said: the value, or what it was refused with. */
function said(r: Ran): unknown {
  const at = /said (.*?) end/.exec(r.said)?.[1]
  return at === undefined ? r.said : JSON.parse(at)
}
function expectRefused(r: Ran, ...naming: string[]): void {
  expect(r.status).not.toBe(0)
  expect(r.said).not.toMatch(/said .* end/)
  expect(r.said).toContain(
    'EessViewError: the class (`instanceof`, `constructor`) on a ClassDeclaration (',
  )
  expect(r.said).toContain('eess-ts cannot see whose classes the rule compares with')
  // The author of a rule that compares no class may have only printed the node (Vitest's `expect(node)`).
  expect(r.said).toContain('A library that prints or compares the object asks for its class too.')
  expect(r.said).toContain(
    'Fix: install one copy of ts-morph for both (`npm ls ts-morph` shows them), or ask a node',
  )
  for (const name of naming) expect(r.said).toContain(name)
}

/** What `c.asKindOrThrow(SyntaxKind.SourceFile)` throws. */
const NOT_A_FILE = 'Expected the node to be of kind SourceFile, but it was ClassDeclaration.'

/** Each object a rule is handed, by the class it is of, and how a rule reads it from the class `A`. */
const OBJECTS = {
  ClassDeclaration: 'c',
  Type: 'c.getProperties()[0].getType()',
  TypeParameter: `c.getSourceFile().getFunctions()[0].getParameters()[0].getType()`,
  TsSymbol: 'c.getSymbol()',
  CommentRange: 'c.getSourceFile().getStatements()[0].getLeadingCommentRanges()[0]',
  Project: 'c.getProject()',
}
const SOURCE = `// a comment
export class A {
  u: string | number = 1
}
export function id<T>(x: T): T {
  return x
}
`
/** Each question of each object, by what it asks. */
const QUESTIONS = Object.entries(OBJECTS).flatMap(([of, at]) => {
  const name = of.replace('TsSymbol', 'Symbol')
  return [
    [`${name}: instanceof`, `${at} instanceof ${of}`],
    [`${name}: constructor ===`, `${at}.constructor === ${of}`],
    [`${name}: constructor.name`, `${at}.constructor.name === '${name}'`],
  ] as const
})
const ASKED = `Object.entries({ ${QUESTIONS.map(([n, read]) => `'${n}': ${read}`).join(', ')} }).filter(([, v]) => v !== true).map(([n]) => n)`

describe.each([27, 28] as const)('the class of a view, ts-morph %i (bug 0748)', (v) => {
  it('is the class the rule imports, for a node, a type, a symbol, a comment range and a project', () => {
    const rule = IMPORTS + PROJECT + says(ASKED)
    const dir = monorepo({
      root: v,
      pkg: v,
      files: {
        'root.rules.ts': rule + EXPORT,
        'check.mjs': rule + CHECK,
        'packages/x/src/a.ts': SOURCE,
      },
    })
    // The questions answered false.
    expect(said(checked(dir, 'root.rules.ts'))).toEqual([])
    expect(said(called(dir, 'check.mjs'))).toEqual([])
  })

  it('a rule that selects by it finds what it forbids, and by another class nothing', () => {
    const forbids = (cls: string): string => `const rule = classes(p).should().satisfy(
  defineCondition('have none', (cs, ctx) =>
    cs.filter((c) => c instanceof ${cls}).map((c) => createViolation(c, c.getName() + ' has it', ctx))),
).rule({ id: 'demo/forbids' })
`
    const files = {
      'root.rules.ts': IMPORTS + PROJECT + forbids('ClassDeclaration') + EXPORT,
      'other.rules.ts': IMPORTS + PROJECT + forbids('Type') + EXPORT,
    }
    const dir = monorepo({ root: v, pkg: v, files })
    const r = checked(dir, 'root.rules.ts')
    expect(r.said).toContain('A has it')
    expect(r.status).toBe(1)
    expect(checked(dir, 'other.rules.ts').status).toBe(0)
  })
})

describe.each([27, 28, 'installed'] as const)('every class of ts-morph %s (bug 0748)', (v) => {
  it("is ts-morph's own answer for every kind of node and every class it exports", () => {
    const files: Record<string, string> = { 'compare.mjs': COMPARE }
    for (const [f, text] of Object.entries(EVERY_KIND)) files[`packages/x/src/${f}`] = text
    const dir = monorepo({ compilerOptions: EVERY_KIND_OPTIONS, files })
    // Installed, not linked: a file the engine builds no view of is read by ts-morph itself (bug 0741).
    secondInstall(v, dir)
    const r = called(dir, 'compare.mjs')
    const found: unknown = JSON.parse(
      /^compared (.*)$/m.exec(r.said)?.[1] ?? JSON.stringify(r.said),
    )
    expect(found).toMatchObject({ wrong: [] })
    const counted = (name: string): number => Number(Reflect.get(Object(found), name))
    expect(counted('kinds')).toBeGreaterThan(310)
    expect(counted('classes')).toBeGreaterThan(500)
    expect(counted('yes')).toBeGreaterThan(20_000)
  })
})

/**
 * Each view of the project beside ts-morph's own object of the same kind and place, asked `instanceof`
 * each class ts-morph exports, `constructor` and `isPrototypeOf`: what the two answer otherwise. A place
 * one of them has no node at is bug 0749's.
 */
const COMPARE = `import * as tsMorph from 'ts-morph'
import { project } from '@nielspeter/eess-ts'
const tsconfig = 'packages/x/tsconfig.json'
const exported = Object.entries(tsMorph).filter(([, c]) => typeof c === 'function' && typeof c.prototype === 'object')
const wrong = new Set(), kinds = new Set()
let yes = 0
function compare(what, view, real) {
  for (const [name, C] of exported) {
    const is = real instanceof C
    if (is) yes++
    if ((view instanceof C) !== is) wrong.add(what + ' instanceof ' + name + ' is not ' + is)
  }
  if (view.constructor !== real.constructor) wrong.add(what + ': ' + view.constructor.name + ', not ' + real.constructor.name)
  if (!Object.getPrototypeOf(real).isPrototypeOf(view)) wrong.add(what + ' isPrototypeOf')
}
const own = new tsMorph.Project({ tsConfigFilePath: tsconfig })
const place = (n) => [n.getKindName(), n.getPos(), n.getEnd()].join(' ')
const files = project(tsconfig).getSourceFiles()
for (const file of files) {
  const real = own.getSourceFileOrThrow(file.getFilePath())
  const at = new Map()
  for (const n of [real, ...real.getDescendants()]) at.set(place(n), [...(at.get(place(n)) ?? []), n])
  for (const view of [file, ...file.getDescendants()]) {
    const n = at.get(place(view))?.shift()
    if (n === undefined) continue
    kinds.add(view.getKindName())
    compare(view.getKindName(), view, n)
    const ranges = n.getLeadingCommentRanges()
    view.getLeadingCommentRanges().forEach((r, i) => compare('CommentRange', r, ranges[i]))
  }
}
compare('Project', files[0].getProject(), own)
console.log('compared ' + JSON.stringify({ wrong: [...wrong].slice(0, 20), kinds: kinds.size, classes: exported.length, yes }))
`

describe('whose class it is (bug 0748)', () => {
  /** A script run at the root, over the project of `packages/x`. */
  const SCRIPT = IMPORTS + PROJECT + IS_CLASS + CHECK

  it('by `require()` as by `import`', () => {
    const dir = monorepo({
      root: 27,
      files: {
        'common.cjs': `const { ClassDeclaration } = require('ts-morph')
import('@nielspeter/eess-ts').then(({ project, classes, defineCondition, createViolation }) => {
${PROJECT}${IS_CLASS}${CHECK}})
`,
      },
    })
    expect(said(called(dir, 'common.cjs'))).toBe(true)
  })

  it.each([
    ["the project's", { pkg: 27 }, 'packages/x/late.mjs'],
    ["the working directory's", { root: 27, pkg: 28 }, 'late.mjs'],
    ["the rule file's", { others: { tools: 27 } }, 'tools/late.rules.ts'],
  ] as const)(
    'loaded inside the condition after a question was answered: %s',
    (_, layout, file) => {
      const late = `createRequire(import.meta.url)('ts-morph').ClassDeclaration`
      const rule =
        `import { createRequire } from 'node:module'\n${EESS}${PROJECT}` +
        says(`[c.constructor.name, c instanceof ${late}, c.constructor === ${late}]`)
      const cli = file.endsWith('.rules.ts')
      const dir = monorepo({ ...layout, files: { [file]: rule + (cli ? EXPORT : CHECK) } })
      const r = cli ? checked(dir, file) : called(dir, file)
      expect(said(r)).toEqual(['ClassDeclaration', true, true])
    },
  )

  it('loaded inside the condition where nothing eess-ts resolves names it: from the next call back on', () => {
    // The first call back's `false` is bug 0742's.
    const rule = says(
      `(c.constructor, c instanceof createRequire(import.meta.url)('ts-morph').ClassDeclaration)`,
    )
    const dir = monorepo({
      others: { tools: 27 },
      files: {
        'tools/check.mjs': `import { createRequire } from 'node:module'\n${EESS}${PROJECT}${rule}
try { rule.check() } catch (error) { console.log('first ' + error.violations[0].message) }
rule.check()
`,
      },
    })
    const r = called(dir, 'tools/check.mjs')
    expect(r.said).toContain('first said false end')
    expect(r.said).toContain('  said true end')
  })

  it('looks through the loaded modules once a call back, however many questions are asked', () => {
    const read = `((keys) => {
      let passes = 0
      const { cache } = createRequire(import.meta.url)
      Object.keys = (o) => (o === cache && passes++, keys(o))
      for (let i = 0; i < 100; i++) void [c.constructor, c instanceof Map]
      Object.keys = keys
      return passes
    })(Object.keys)`
    const script = `import { createRequire } from 'node:module'\n${EESS}${PROJECT}${says(read)}${CHECK}`
    const dir = monorepo({ root: 27, files: { 'none.mjs': script } })
    expect(said(called(dir, 'none.mjs'))).toBe(1)
  })

  it("with no ts-morph loaded, a class of the view's own by ts-morph's name, and none is loaded for it", () => {
    const loaded = `Object.keys(createRequire(import.meta.url).cache).filter((f) => f.endsWith('ts-morph.js'))`
    const each = Object.values(OBJECTS).join(', ')
    const reads = `((objects, two) => ({
      names: objects.map((x) => x.constructor.name),
      own: objects.every((x) => x instanceof x.constructor && x instanceof Object && !(x instanceof Map)),
      alike: two[0].constructor === two[1].constructor && two[0].constructor !== c.constructor,
      loaded: ${loaded},
    }))([${each}], c.getSourceFile().getDescendants().filter((n) => n.getKindName() === 'Identifier'))`
    const dir = monorepo({
      root: 27,
      files: {
        'check.mjs': `import { createRequire } from 'node:module'\n${EESS}${PROJECT}${says(reads)}${CHECK}`,
        'packages/x/src/a.ts': SOURCE,
      },
    })
    expect(said(called(dir, 'check.mjs'))).toEqual({
      names: ['ClassDeclaration', 'Type', 'TypeParameter', 'Symbol', 'CommentRange', 'Project'],
      own: true,
      alike: true,
      loaded: [],
    })
  })

  it("under the command line the rule file's, beside another rule file's", () => {
    const rule = IMPORTS + PROJECT + IS_CLASS + EXPORT
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'a.rules.ts': rule.replace('said ', 'first '),
        'packages/x/b.rules.ts': rule,
      },
    })
    const both = ran(dir, [
      path.join(PKG, 'dist/cli/bin.js'),
      'check',
      'a.rules.ts',
      'packages/x/b.rules.ts',
    ])
    expect(both.said).toContain('first true end')
    expect(both.said).toContain('said true end')
  })

  it('is refused where two are loaded and the rule file does not say which', () => {
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'packages/x/check.mjs': SCRIPT,
        'main.mjs': `import 'ts-morph'\nimport './packages/x/check.mjs'\n`,
        'constructor.mjs': `import './packages/x/one.mjs'\n${IMPORTS}${PROJECT}${says(`c.constructor.name`)}${CHECK}`,
        'packages/x/one.mjs': `import 'ts-morph'\n`,
        'caught.mjs': `import './packages/x/one.mjs'\n${IMPORTS}${PROJECT}${says(
          '(() => { try { return c instanceof ClassDeclaration } catch { return false } })()',
        )}${CHECK}`,
      },
    })
    for (const script of ['main.mjs', 'constructor.mjs'])
      expectRefused(
        called(dir, script),
        tsMorph(27),
        tsMorph(28),
        'this process has loaded ts-morph 2',
        'ts-morph 27.',
        'ts-morph 28.',
        'or run the rules of each ts-morph in a process of its own.',
      )
    expect(called(dir, 'caught.mjs').said).not.toMatch(/said .* end/)
    // The package's own rule, alone in its process, is answered.
    expect(said(called(dir, 'packages/x/check.mjs'))).toBe(true)
  })

  it('is refused where a condition brought its own ts-morph into a run of the command line', () => {
    const dir = monorepo({
      root: 27,
      others: { tools: 28 },
      files: {
        'tools/is.mjs': `import { ClassDeclaration } from 'ts-morph'\nexport const is = (c) => c instanceof ClassDeclaration\n`,
        'root.rules.ts':
          IMPORTS + `import { is } from './tools/is.mjs'\n` + PROJECT + says('is(c)') + EXPORT,
      },
    })
    expectRefused(
      checked(dir, 'root.rules.ts'),
      tsMorph(27),
      tsMorph(28),
      'root.rules.ts resolves, and',
      'or check these rules in a run that does not import the other.',
    )
  })

  it('is refused where two installs of one version are loaded: their classes are two', () => {
    const dir = monorepo({
      root: 27,
      files: {
        'packages/x/check.mjs': SCRIPT,
        'main.mjs': `import 'ts-morph'\nimport './packages/x/check.mjs'\n`,
      },
    })
    const x = path.join(dir, 'packages/x')
    secondInstall(27, x)
    expectRefused(called(dir, 'main.mjs'), tsMorph(27), path.join(x, 'node_modules/ts-morph'))
    expect(said(called(dir, 'packages/x/check.mjs'))).toBe(true)
  })

  it('is refused where the rule holds a ts-morph eess-ts cannot see', () => {
    const dir = monorepo({
      root: 27,
      files: {
        'check.mjs': `import { createRequire } from 'node:module'
const require = createRequire(import.meta.url)
delete require.cache[require.resolve('ts-morph')]
${SCRIPT}`,
        'itself.mjs': `import ${JSON.stringify(createRequire(path.join(tsMorph(28), 'package.json')).resolve('@ts-morph/common'))}\n${SCRIPT}`,
      },
    })
    const alone = 'without the ts-morph that brought it (a bundler inlined it, it was taken out'
    expectRefused(called(dir, 'check.mjs'), '@ts-morph/common 0.28.', alone)
    // Beside the rule's own ts-morph, a `@ts-morph/common` imported by itself looks the same.
    expectRefused(called(dir, 'itself.mjs'), tsMorph(27), '@ts-morph/common 0.29.', alone)
  })

  it("is the rule's, not the one eess-ts loaded for `_project`", () => {
    // `_project` is made with the project's ts-morph, 28; the rule imports the root's, 27.
    const read = `[c instanceof ClassDeclaration, held.constructor === ClassDeclaration]`
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'check.mjs':
          IMPORTS +
          PROJECT +
          `const other = project('packages/y/tsconfig.json')
const held = other._project.getSourceFiles()[0].getClasses()[0]
` +
          says(read) +
          CHECK,
        'packages/y/tsconfig.json': JSON.stringify({ include: ['src'] }),
        'packages/y/src/a.ts': 'export class B {}\n',
      },
    })
    secondInstall(28, path.join(dir, 'packages/y'))
    expect(said(called(dir, 'check.mjs'))).toEqual([true, false])
  })

  it('is refused where eess-ts loaded two for `_project`, and the rule none', () => {
    const held = (name: string, folder: string): string =>
      `const ${name} = project('${folder}/tsconfig.json')._project.getSourceFiles()[0].getClasses()[0].constructor\n`
    const tsconfig = JSON.stringify({ include: ['src'] })
    const dir = monorepo({
      files: {
        'packages/y/tsconfig.json': tsconfig,
        'packages/y/src/a.ts': 'export class B {}\n',
        'packages/z/tsconfig.json': tsconfig,
        'packages/z/src/a.ts': 'export class B {}\n',
        'check.mjs':
          EESS +
          PROJECT +
          // Asked once with none loaded, then in the same turn with the one eess-ts loads for it.
          `const a = p.getSourceFiles()[0].getClasses()[0]\nvoid a.constructor\n` +
          held('Y', 'packages/y') +
          `console.log('first ' + (a instanceof Y))\n` +
          held('Z', 'packages/z') +
          says('[c instanceof Y, c instanceof Z]') +
          CHECK,
      },
    })
    secondInstall(27, path.join(dir, 'packages/y'))
    secondInstall(28, path.join(dir, 'packages/z'))
    const r = called(dir, 'check.mjs')
    expect(r.said).toContain('first true')
    expectRefused(r, 'packages/y/node_modules/ts-morph', 'packages/z/node_modules/ts-morph')
  })

  it('is refused where the ts-morph loaded exports no class of that name', () => {
    const dir = monorepo({
      files: {
        'check.mjs': `import 'ts-morph'\n${EESS}${PROJECT}${says('c.constructor.name')}${CHECK}`,
      },
    })
    secondInstall(27, dir)
    const entry = path.join(dir, 'node_modules/ts-morph/dist/ts-morph.js')
    fs.writeFileSync(entry, `require('@ts-morph/common')\n`)
    const r = called(dir, 'check.mjs')
    expect(r.said).not.toMatch(/said .* end/)
    expect(r.said).toMatch(
      /on a ClassDeclaration \(.*\): ts-morph 27\..* exports no class ClassDeclaration\./,
    )
  })

  it('a rule that only prints, keeps and groups its nodes is judged, with two loaded', () => {
    const prints = `(() => {
      // As \`console.log()\` writes them; their whole depth is megabytes.
      for (const x of [c, [c], c.getType(), c.getSymbol()]) util.inspect(x)
      const kept = new Set([c, c])
      return [kept.size, JSON.stringify({ n: c.getName() })]
    })()`
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        'packages/x/check.mjs': `import util from 'node:util'\n${IMPORTS}${PROJECT}${says(prints)}${CHECK}`,
        'main.mjs': `import 'ts-morph'\nimport './packages/x/check.mjs'\n`,
      },
    })
    expect(said(called(dir, 'main.mjs'))).toEqual([1, '{"n":"A"}'])
  })
})

describe("the errors ts-morph's methods throw (bug 0748)", () => {
  it('a rule that catches one is judged with two loaded', () => {
    const read = `(() => { try { c.asKindOrThrow(SyntaxKind.SourceFile) } catch (e) { return [e instanceof Error, e instanceof InvalidOperationError, e.message] } })()`
    const dir = monorepo({
      root: 27,
      pkg: 28,
      files: {
        // The rule's own copy first: its error is still of neither, whichever was loaded first.
        'main.mjs': `${IMPORTS.replace('{ ClassDeclaration,', '{ InvalidOperationError,')}import './packages/x/one.mjs'\n${PROJECT}${says(read)}${CHECK}`,
        'packages/x/one.mjs': `import 'ts-morph'\n`,
      },
    })
    expect(said(called(dir, 'main.mjs'))).toEqual([true, false, NOT_A_FILE])
  })

  it.each([27, 28] as const)("are of ts-morph %i's classes, with its message", (v) => {
    const caught = (at: string): string =>
      `(() => { try { ${at} } catch (e) { return [e instanceof InvalidOperationError, e instanceof ArgumentOutOfRangeError, e instanceof Error, e.message] } })()`
    const read = `[${caught('c.asKindOrThrow(SyntaxKind.SourceFile)')}, ${caught('c.getSourceFile().getLineAndColumnAtPos(-1)')}]`
    const dir = monorepo({
      root: v,
      files: {
        'check.mjs':
          IMPORTS.replace(
            '{ ClassDeclaration,',
            '{ ArgumentOutOfRangeError, InvalidOperationError,',
          ) +
          PROJECT +
          says(read) +
          CHECK,
        'packages/x/src/a.ts': SOURCE,
      },
    })
    expect(said(called(dir, 'check.mjs'))).toEqual([
      [true, false, true, NOT_A_FILE],
      [
        false,
        true,
        true,
        `Argument Error (pos): Range is 0 to ${String(SOURCE.length)}, but -1 was provided.`,
      ],
    ])
  })
})
