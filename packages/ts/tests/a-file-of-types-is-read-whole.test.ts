import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type Node, type SourceFile } from 'ts-morph'
import {
  definePredicate,
  expression,
  functions,
  modules,
  project,
  property,
  smells,
} from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1134: forms that the types of `next`, `@types/node` and TypeScript itself hold, each of which
 * refused every rule whose own function reached the file, or was read otherwise than ts-morph reads it.
 * The whole of each is `native/conformance/cases/ts-view/comment-forms.json`.
 */
const takes = (comment: string): string =>
  `${comment}\nexport function label(text: string): string { return text }\n`

const REFUSED: Record<string, string> = {
  'name before a template': takes('/** Returns a {@link KeyObject `KeyObject`} of it. */'),
  'parameter before a template': takes('/** @param [text] `HTTP` status code */'),
  'name before a string': takes("/** @see KeyObject's own words. */"),
  'name in braces': takes('/** For the first of them, @see {visitNode}. */'),
  'member after @see': takes('/** @see KeyObject#export of it */'),
  'number after a parameter': takes('/** @param text.5 the words */'),
  'accessor in an interface':
    'export interface label {\n  /** The style. */\n  get style(): string\n  set style(value: string)\n}\n',
}

const OTHERWISE: Record<string, string> = {
  'reserved word after @see': takes('/** @see this.name of it */'),
  'reserved word for a member': takes('/** {@link KeyObject#default} */'),
  'list among the members of a parameter': takes('/** @param text.of[] the words */'),
  'space between two links': takes('/**\n {@link KeyObject}\n\n {@link Hash}\n */'),
  'no-break space after a dot': takes('/** @see KeyObject.\u00a0More of it */'),
  'member of a parameter in brackets': takes(
    '/**\n * @param {Object} text\n * @param {boolean} [text.flip=true]\n */',
  ),
  'default of a template': takes('/** @template [T = string ] the words */'),
  'comment on a member of a tuple':
    'export type label = [\n  /** The first name. */\n  first: string,\n  /** The rest. */\n  ...rest: string[],\n]\n',
}

const FILES: Record<string, string> = { ...REFUSED, ...OTHERWISE }

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1134-'))
  for (const [form, text] of Object.entries(FILES)) {
    mkdirSync(join(dir, form, 'src'), { recursive: true })
    writeFileSync(join(dir, form, 'src/label.ts'), text)
    writeFileSync(
      join(dir, form, 'src/uses.ts'),
      "import { label } from './label'\nexport type Own = label\n",
    )
    writeFileSync(join(dir, form, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  }
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** Every node a function finds in a file: its kind, where it stands, its line and its text. */
const nodesOf = (f: SourceFile): string[] =>
  f
    .getDescendants()
    .map(
      (n: Node) =>
        `${n.getKindName()} ${String(n.getPos())}/${String(n.getStart())}-${String(n.getEnd())} line ${String(n.getStartLineNumber())} ${JSON.stringify(n.getText())}`,
    )

describe.each(Object.keys(FILES))('a file with a %s', (form) => {
  it('is reached by a rule that walks the imports, and is read there as ts-morph reads it', () => {
    let seen: string[] = []
    const found = modules(project(join(dir, form, 'tsconfig.json')))
      .that()
      .satisfy(
        definePredicate<SourceFile>('import label.ts', (f) =>
          f.getImportDeclarations().some((d) => {
            const to = d.getModuleSpecifierSourceFile()
            if (to !== undefined) seen = nodesOf(to)
            return to !== undefined
          }),
        ),
      )
      .should()
      .notImportFrom('**/label.ts')
      .rule({ id: `walk/${form}`, because: 'the walk reads what the import leads to' })
      .violations()
    expect(found.map((v) => v.file)).toEqual([join(dir, form, 'src/uses.ts')])
    const tsm = new Project({ useInMemoryFileSystem: true })
    expect(seen).toEqual(nodesOf(tsm.createSourceFile('/f.ts', FILES[form] ?? '')))
  })
})

describe("eess's own rule over function bodies", () => {
  it.each([
    ['a name that ends in a dot', '/** @see button-label. */'],
    ['a name before a template', '/** {@link KeyObject `KeyObject`} */'],
    ['a name in braces', '/** @see {visitNode}. */'],
    ['an accessor in a type', 'type T = { get style(): string }'],
  ])('is judged over a body that holds %s', (_, held) => {
    const own = join(dir, 'bodies')
    mkdirSync(join(own, 'src'), { recursive: true })
    writeFileSync(join(own, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
    for (const name of ['one', 'two'])
      writeFileSync(
        join(own, 'src', `${name}.ts`),
        `export function ${name}(a: number): number {\n  ${held}\n  const next = a + 1\n  const twice = next * 2\n  const least = Math.min(twice, 3)\n  if (twice > 4) return twice - next\n  return a + next + least\n}\n`,
      )
    const found = smells
      .duplicateBodies(project(join(own, 'tsconfig.json')))
      .minLines(3)
      .rule({ id: 'own/no-duplicates', because: 'two functions of one body are one' })
      .violations()
    expect(found).toHaveLength(1)
  })

  // Where the engine built no walk of a file, a finding of a match in it had no identity, and a baseline
  // knew it by its message instead: another key than the same finding has beside any other comment.
  it('knows a finding by one identity, whatever comment stands in its file', () => {
    const own = join(dir, 'identities')
    mkdirSync(join(own, 'src'), { recursive: true })
    writeFileSync(join(own, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
    const identities = (comment: string): unknown[] => {
      writeFileSync(
        join(own, 'src/a.ts'),
        `${comment}\nexport function f(a: number): unknown { return { secret: a, home: process.env } }\n`,
      )
      resetProjectCache()
      const p = project(join(own, 'tsconfig.json'))
      return [property('secret'), expression(/process/)].flatMap((match) =>
        functions(p)
          .should()
          .notContain(match)
          .rule({ id: 'own/none', because: 'it is named by where it stands' })
          .violations()
          .map((v) => v.identity),
      )
    }
    const plain = identities('/** the words */')
    expect(plain).toHaveLength(2)
    expect(plain).not.toContain(undefined)
    for (const comment of ['/** @see name. */', '/** {@link A `A`} */', '/** @see A#own */'])
      expect(identities(comment), comment).toEqual(plain)
  })
})
