import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type Node, type SourceFile } from 'ts-morph'
import { definePredicate, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1132: a JSDoc name that ends in a dot, an ordinary sentence's full stop, refused every rule
 * whose own function reached the file. TypeScript reads the name as a dotted one whose last part is
 * missing, and a function reads it as ts-morph does. The forms TypeScript's scanner tells apart are
 * the engine's recorded cases (`native/conformance/cases/ts-view/names-ending-in-a-dot.json`).
 */

const DOTTED: Record<string, string> = {
  see: '/**\n * The words of a button.\n * @see button-label.\n */\nexport const label = "Save"\n',
  link: '/** The words of a button, as {@link button-label.} has them. */\nexport const label = "Save"\n',
  parameter: '/** @param text. */\nexport function label(text: string): string { return text }\n',
  class: 'class Base {}\n/** @extends {Base.} */\nexport class label extends Base {}\n',
}

/**
 * A type after a parameter's name: the first fix refused it after a name in brackets, by a dot that
 * was not there, though such a file was judged before.
 */
const typed = (comment: string): string =>
  `${comment}\nexport function label(text: string): string { return text }\n`
const TYPED: Record<string, string> = {
  'name in brackets': typed('/** @param [text] {string} the words */'),
  'name with a default': typed("/** @param [text='a'] {string} the words */"),
  'name of a list': typed('/** @param text[] {string} the words */'),
  'name that ends in a dot': typed('/** @param text. {string} the words */'),
}

const FILES: Record<string, string> = { ...DOTTED, ...TYPED }

let dir = ''
/** A project of its own for each form: `uses.ts` imports `label.ts`, which holds it. */
const tsconfigOf = (form: string): string => join(dir, form, 'tsconfig.json')
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1132-'))
  for (const form of Object.keys(FILES)) {
    mkdirSync(join(dir, form, 'src'), { recursive: true })
    writeFileSync(join(dir, form, 'src/label.ts'), FILES[form] ?? '')
    writeFileSync(
      join(dir, form, 'src/uses.ts'),
      "import { label } from './label'\nexport const own = label\n",
    )
    writeFileSync(tsconfigOf(form), JSON.stringify({ include: ['src'] }))
  }
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** Every node a function finds in a file: its kind, where it stands and its text, a missing name's empty one too. */
const nodesOf = (f: SourceFile): string[] =>
  f
    .getDescendants()
    .map(
      (n: Node) =>
        `${n.getKindName()} ${String(n.getPos())}/${String(n.getStart())}-${String(n.getEnd())} ${JSON.stringify(n.getText())}`,
    )

describe.each(Object.keys(FILES))('a file with a JSDoc %s', (form) => {
  /** The rule `modules` that import `label.ts` do not, its selection by a function that follows imports. */
  const walked = (read: (to: SourceFile) => void) =>
    modules(project(tsconfigOf(form)))
      .that()
      .satisfy(
        definePredicate<SourceFile>('import label.ts', (f) =>
          f.getImportDeclarations().some((d) => {
            const to = d.getModuleSpecifierSourceFile()
            if (to !== undefined) read(to)
            return to !== undefined
          }),
        ),
      )
      .should()
      .notImportFrom('**/label.ts')
      .rule({ id: `walk/${form}`, because: 'the walk reads what the import leads to' })
      .violations()

  it('is reached by a rule that walks the imports, and the rule is judged', () => {
    const found = walked(() => {})
    expect(found.map((v) => v.file)).toEqual([join(dir, form, 'src/uses.ts')])
  })

  it('is read there as ts-morph reads it', () => {
    let seen: string[] = []
    walked((to) => (seen = nodesOf(to)))
    const tsm = new Project({ useInMemoryFileSystem: true })
    expect(seen).toEqual(nodesOf(tsm.createSourceFile('/f.ts', FILES[form] ?? '')))
    const missing = seen.filter((n) => n.startsWith('Identifier ') && n.endsWith(' ""'))
    expect(missing).toHaveLength(form in DOTTED || form === 'name that ends in a dot' ? 1 : 0)
  })
})
