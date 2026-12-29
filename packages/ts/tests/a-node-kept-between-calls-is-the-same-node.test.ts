// What a rule's own function is handed is one object per project, file and node (bug 1144): a node
// kept from one call is found by the next, across two elements, two functions of a rule and two
// rules, by every way to compare objects and by every road to a node. A file eess builds no view of
// (a directive in a namespace inside a function, `reader`'s refused form) puts its whole project in
// ts-morph's own tree, so the same holds there. Judged as ts-morph's own tree judged it before 1.0.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { tmpdir } from 'node:os'
import type { ClassDeclaration, Node, SourceFile } from 'ts-morph'
import { SyntaxKind } from 'ts-morph'
import { defineCondition, definePredicate } from '@nielspeter/eess'
import { calls, classes, functions, modules, types, workspace } from '../src/index.js'
import { createViolation } from '../src/core/violation.js'
import { project, resetProjectCache, type ArchProject } from '../src/core/project.js'
import type { ExpressionMatcher } from '../src/helpers/matchers.js'

/** A form the engine builds no view of. */
const UNREAD =
  'export function outer(): string { namespace N { "use strict"; y; z } return String(N) }\n'
const FILES: Record<string, string> = {
  'p.ts':
    'export const p = 1\n// before\nexport class K {\n  m(): number { return p } // after\n}\nexport interface I { a: string }\n' +
    '// two syntax lists lie at one place in the next\n/** é @param n how many */\n' +
    'export const l = (n: number) => new Array<string | undefined>(n)\n',
  'a.ts':
    "import { p } from './p'\n/** what `fa` is */\nexport function fa(): number { return Number(p) }\n",
}
const importing = "import { p } from './p'\nexport function fb(): number { return Number(p) }\n"

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-one-object-'))
  for (const [name, b] of [
    ['read', importing],
    ['unread', importing + UNREAD],
  ] as const) {
    mkdirSync(join(dir, name, 'src'), { recursive: true })
    for (const [file, text] of Object.entries({ ...FILES, 'b.ts': b }))
      writeFileSync(join(dir, name, 'src', file), text)
    for (const config of ['tsconfig.json', 'tsconfig.other.json'])
      writeFileSync(
        join(dir, name, config),
        JSON.stringify({
          compilerOptions: { strict: true, module: 'esnext', moduleResolution: 'bundler' },
          include: ['src'],
        }),
      )
  }
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** The file `f` imports first. */
const imported = (f: SourceFile): SourceFile | undefined =>
  f.getImportDeclarations()[0]?.getModuleSpecifierSourceFile()

/** Each way an author keeps what a function was handed, and asks for it again. */
const KEEPERS: Record<string, () => { keep: (n: object) => void; kept: (n: object) => boolean }> = {
  Set: () => {
    const s = new Set<object>()
    return { keep: (n) => void s.add(n), kept: (n) => s.has(n) }
  },
  'a Map key': () => {
    const m = new Map<object, true>()
    return { keep: (n) => void m.set(n, true), kept: (n) => m.has(n) }
  },
  '===': () => {
    const l: object[] = []
    return { keep: (n) => void l.push(n), kept: (n) => l.some((k) => k === n) }
  },
  includes: () => {
    const l: object[] = []
    return { keep: (n) => void l.push(n), kept: (n) => l.includes(n) }
  },
  WeakSet: () => {
    const s = new WeakSet()
    return { keep: (n) => void s.add(n), kept: (n) => s.has(n) }
  },
}

for (const name of ['read', 'unread'] as const) {
  const what =
    name === 'read' ? 'a project eess reads whole' : 'a project with a file eess builds no view of'
  describe(`one object per node, in ${what}`, () => {
    const opened = (): ArchProject => project(join(dir, name, 'tsconfig.json'))

    for (const [how, keeper] of Object.entries(KEEPERS)) {
      it(`across two calls of a predicate, by ${how}: no file imports a file another one imports`, () => {
        const { keep, kept } = keeper()
        const again = definePredicate<SourceFile>('import a file another one imports', (f) => {
          const to = imported(f)
          if (to === undefined) return false
          const seen = kept(to)
          keep(to)
          return seen
        })
        const found = modules(opened()).that().satisfy(again).should().notExist().violations()
        expect(found.map((v) => basename(v.file))).toEqual(['b.ts'])
      })

      it(`across a rule's predicate and its condition, by ${how}`, () => {
        const { keep, kept } = keeper()
        const note = definePredicate<SourceFile>('be noted', (f) => {
          keep(f)
          return true
        })
        const noted = defineCondition<SourceFile>('not be noted', (fs, ctx) =>
          fs.filter((f) => kept(f)).map((f) => createViolation(f, 'noted', ctx)),
        )
        const rule = modules(opened()).that().satisfy(note).should().satisfy(noted)
        expect(rule.violations().map((v) => basename(v.file))).toEqual(['a.ts', 'b.ts', 'p.ts'])
      })

      it(`across two rules, by ${how}`, () => {
        const { keep, kept } = keeper()
        const p = opened()
        const note = definePredicate<ClassDeclaration>('be noted', (c) => {
          keep(c)
          return true
        })
        classes(p).that().satisfy(note).should().beExported().violations()
        const noted = definePredicate<ClassDeclaration>('be noted before', (c) => kept(c))
        const found = classes(p).that().satisfy(noted).should().notExist().violations()
        expect(found.map((v) => v.element)).toEqual(['K'])
      })
    }

    it('across two calls of a condition', () => {
      const led = new Set<SourceFile>()
      const once = defineCondition<SourceFile>('import what no other file imports', (fs, ctx) =>
        fs.flatMap((f) => {
          const to = imported(f)
          if (to === undefined) return []
          if (led.has(to)) return [createViolation(f, 'imported twice', ctx)]
          led.add(to)
          return []
        }),
      )
      const p = opened()
      const one = (file: string) =>
        modules(p).that().resideInFile(`**/${file}`).should().satisfy(once).violations()
      expect(one('a.ts')).toHaveLength(0)
      expect(one('b.ts').map((v) => v.message)).toEqual(['imported twice'])
    })

    it('across two matchers, and a matcher and a predicate', () => {
      const seen = new Set<Node>()
      const matcher = (description: string, matches: (n: Node) => boolean): ExpressionMatcher => ({
        description,
        syntaxKinds: [SyntaxKind.CallExpression, SyntaxKind.JSDoc],
        matches,
      })
      const noting = matcher('a call or a comment, noted', (n) => {
        seen.add(n)
        seen.add(n.getSourceFile())
        return false
      })
      const p = opened()
      const inA = () => modules(p).that().resideInFile('**/a.ts')
      const lines = (vs: readonly { file: string; line: number }[]) =>
        vs.map((v) => `${basename(v.file)}:${String(v.line)}`).sort()
      expect(inA().should().notContain(noting).violations()).toHaveLength(0)
      const again = matcher('one noted before', (n) => seen.has(n))
      expect(lines(inA().should().notContain(again).violations())).toEqual(['a.ts:2', 'a.ts:3'])
      const noted = definePredicate<SourceFile>('hold a noted node', (f) => seen.has(f))
      const holding = modules(p).that().satisfy(noted).should().notExist().violations()
      expect(lines(holding)).toEqual(['a.ts:1'])
      // Of the file eess cannot read it has no nodes to name to a matcher: refused by name, never judged on some.
      const all = () => modules(p).should().notContain(again).violations()
      if (name === 'read') expect(lines(all())).toEqual(['a.ts:2', 'a.ts:3'])
      else expect(all).toThrow(/the native view of .*b\.ts is not built: a directive/)
    })

    it('a function, a call and a type are one object each, across predicates, rules and subjects()', () => {
      const p = opened()
      const listed = (keep: unknown[]) =>
        definePredicate<unknown>('be listed', (x) => {
          keep.push(x)
          return true
        })
      const roads: Record<string, () => unknown[][]> = {
        functions: () => {
          const one: unknown[] = []
          const two: unknown[] = []
          const three: unknown[] = []
          functions(p)
            .that()
            .satisfy(listed(one))
            .and()
            .satisfy(listed(two))
            .should()
            .beExported()
            .violations()
          functions(p).that().satisfy(listed(three)).should().beExported().violations()
          return [one, two, three, [...functions(p).subjects()], [...functions(p).subjects()]]
        },
        calls: () => {
          const one: unknown[] = []
          const two: unknown[] = []
          calls(p)
            .that()
            .satisfy(listed(one))
            .and()
            .satisfy(listed(two))
            .should()
            .notExist()
            .violations()
          return [one, two, [...calls(p).subjects()]]
        },
        types: () => {
          const one: unknown[] = []
          const two: unknown[] = []
          types(p)
            .that()
            .satisfy(listed(one))
            .and()
            .satisfy(listed(two))
            .should()
            .notExist()
            .violations()
          return [one, two, [...types(p).subjects()]]
        },
      }
      for (const [builder, handed] of Object.entries(roads)) {
        // Each object handed, by its number in the first list; one handed for the first time later is -1.
        const [first = [], ...others] = handed().map((l) => [...new Set(l)])
        const numbered = others.map((l) => l.map((x) => first.indexOf(x)))
        expect({ builder, any: first.length > 0, numbered }).toEqual({
          builder,
          any: true,
          numbered: others.map(() => first.map((_, k) => k)),
        })
      }
    })

    it('by every road to a file: a rule, an import, a parent, a declaration, getSourceFiles() before and after', () => {
      const p = opened()
      const before = p.getSourceFiles()
      const roads: Record<string, SourceFile | undefined> = {}
      let handed: SourceFile | undefined
      const look = definePredicate<SourceFile>('be looked at', (f) => {
        if (f.getBaseName() === 'p.ts') handed = f
        if (f.getBaseName() !== 'b.ts') return true
        roads['an import'] = imported(f)
        const named = f.getImportDeclarations()[0]?.getNamedImports()[0]
        const declared = named?.getSymbol()?.getAliasedSymbol()?.getDeclarations()[0]
        roads['a declaration, through the checker'] = declared?.getSourceFile()
        roads['the parents of a node'] = declared?.getFirstAncestorByKind(SyntaxKind.SourceFile)
        return true
      })
      modules(p).that().satisfy(look).should().beImported().violations()
      roads['getSourceFiles() before'] = before.find((f) => f.getBaseName() === 'p.ts')
      roads['getSourceFiles() after'] = p.getSourceFiles().find((f) => f.getBaseName() === 'p.ts')
      roads['a class of subjects()'] = classes(p).subjects()[0]?.getSourceFile()
      expect(handed).toBeDefined()
      for (const [road, file] of Object.entries(roads)) expect(file === handed, road).toBe(true)
    })

    it("a node's comments, its symbol and its project are one object each, across two functions", () => {
      const asked: unknown[][] = [[], []]
      const ask = (into: unknown[]) =>
        definePredicate<ClassDeclaration>('be asked', (c) => {
          const [first] = c.getMethods()
          into.push(c.getLeadingCommentRanges()[0], first?.getTrailingCommentRanges()[0])
          into.push(c.getSymbol(), c.getProject(), c.compilerNode, c.getChildren()[0])
          return true
        })
      const [one = [], two = []] = asked
      const asking = classes(opened()).that().satisfy(ask(one)).and().satisfy(ask(two))
      asking.should().beExported().violations()
      const same = one.map((x, k) => (x === undefined ? 'not found' : x === two[k]))
      expect(same).toEqual([true, true, true, true, true, true])
    })

    it('two projects over one file are two trees, as two ts-morph projects were', () => {
      const seen = new Set<SourceFile>()
      const fresh = definePredicate<SourceFile>('be new', (f) => {
        const known = seen.has(f)
        seen.add(f)
        return !known
      })
      for (const config of ['tsconfig.json', 'tsconfig.other.json']) {
        const p = project(join(dir, name, config))
        const found = modules(p).that().satisfy(fresh).should().notExist().violations()
        expect(found.map((v) => basename(v.file))).toEqual(['a.ts', 'b.ts', 'p.ts'])
      }
    })

    it('in a workspace, whichever tsconfig is named first', () => {
      const p = workspace([
        join(dir, name, 'tsconfig.other.json'),
        join(dir, name, 'tsconfig.json'),
      ])
      const seen = new Set<SourceFile>()
      const again = definePredicate<SourceFile>('import a file another one imports', (f) => {
        const to = imported(f)
        const known = to !== undefined && seen.has(to)
        if (to !== undefined) seen.add(to)
        return known
      })
      const found = modules(p).that().satisfy(again).should().notExist().violations()
      expect(found.map((v) => basename(v.file))).toEqual(['b.ts'])
      const listed = p.getSourceFiles().filter((f) => seen.has(f))
      expect(listed.map((f) => f.getBaseName())).toEqual(['p.ts'])
    })
  })
}

it("a matcher that names no kind is asked of the same nodes in ts-morph's tree as in eess's", () => {
  const asked = (name: 'read' | 'unread'): string[] => {
    const nodes: string[] = []
    const every: ExpressionMatcher = {
      description: 'any node',
      matches: (n) => {
        nodes.push(
          `${n.getKindName()} ${String(n.getPos())} ${String(n.getStart())}-${String(n.getEnd())} in ${String(n.getParent()?.getKindName())}`,
        )
        return false
      },
    }
    const p = project(join(dir, name, 'tsconfig.json'))
    modules(p).that().resideInFile('**/p.ts').should().notContain(every).violations()
    return nodes
  }
  const read = asked('read')
  expect(asked('unread')).toEqual(read)
  // What a node cannot be told from by its span alone, or its start: a comment, a JSDoc comment, two lists at one place.
  const counts = new Map<string, number>()
  for (const n of read) counts.set(n, (counts.get(n) ?? 0) + 1)
  expect(read.some((n) => n.startsWith('SingleLineCommentTrivia'))).toBe(true)
  expect(read.some((n) => n.startsWith('JSDocParameterTag'))).toBe(true)
  const places = read.map((n) => n.split(' in ')[0])
  expect(new Set(places).size).toBeLessThan(places.length)
})
