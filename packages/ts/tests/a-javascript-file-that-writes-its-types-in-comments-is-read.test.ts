import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, SyntaxKind, type Node, type SourceFile } from 'ts-morph'
import { defineCondition, definePredicate, modules, project } from '../src/index.js'
import { createViolation } from '../src/core/violation.js'
import { resetProjectCache } from '../src/core/project.js'
import type { ExpressionMatcher } from '../src/helpers/matchers.js'

/**
 * Bug 1140: a JavaScript project says its types in comments, and one `@import`, `@typedef`, `@callback`
 * or `@overload` in a file refused every rule whose own function reached the file, or searched it. Each
 * form is read as ts-morph reads it. The whole of each is
 * `native/conformance/cases/ts-view/type-tags.json`.
 */
const FORMS: Record<string, string> = {
  'an @import of names': "/** @import { Shape, Other as Renamed } from './types.js' */",
  'an @import over lines':
    "/**\n * @import Shape, {\n *   First,\n *   type Second,\n * } from './types.js'\n */",
  'an @import of a namespace': "/** @import * as types from './types.js' the types */",
  'an @import with attributes': "/** @import { data } from './d.json' with { type: 'json' } */",
  'a @typedef of a type': '/** @typedef {string | number} Shape */',
  'a @typedef of an object':
    '/**\n * A shape.\n *\n * @typedef {Object} Shape of {@link area}\n * @property {string} name its name\n * @property {Object} [size]\n * @property {number} size.width\n */',
  'a @typedef with a @type':
    '/**\n * @typedef Shape\n * @type {{ name: string }} and {@link area}\n */',
  'a @callback':
    '/**\n * @callback Visit what it does\n * @param {string} name of {@link area}\n * @param {number} [depth]\n * @returns {boolean}\n */',
  'an @overload, two of them':
    '/**\n * @overload\n * @param {string} name\n * @returns {string}\n *\n * @overload\n * @param {number} name\n * @returns {number}\n */',
  'a @type with no braces': '/** @type Shape of {@link area} */',
  'a @this with no braces, and an @enum of nothing': '/**\n * @this   Shape\n * @enum\n */',
  'a @see of a word in backticks': '/** @see `area()` */',
  'a type predicate': '/** @returns {value is Shape} whether it is one */',
  'any type in a union and a list': '/** @param {string|*} a @param {*[]} b */',
  "JSDoc's function type in a union":
    '/** @param {Shape | function(string, number=): Shape} make */',
  "JSDoc's function type of functions":
    '/** @param {function(function(Shape), (string|number)): Shape} make */',
  'the name path of an inner type': '/** @param {Mark~options} [options] what to mark */',
  'a parameter with no name': '/** @param {Shape} */',
  'a @typedef in a namespace': "/** @typedef {import('./types.js').Shape} Types.Shape */",
}

const fileOf = (comment: string): string =>
  `${comment}\n/** @param {Shape} shape */\nexport function area(shape) { return String(shape.name) }\n`

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1140-'))
  for (const [form, comment] of Object.entries(FORMS)) {
    const at = join(dir, form)
    mkdirSync(join(at, 'src'), { recursive: true })
    writeFileSync(join(at, 'src/shapes.js'), fileOf(comment))
    writeFileSync(
      join(at, 'src/uses.js'),
      "import { area } from './shapes.js'\nexport const own = area\n",
    )
    writeFileSync(
      join(at, 'tsconfig.json'),
      JSON.stringify({
        compilerOptions: { allowJs: true, module: 'esnext', moduleResolution: 'bundler' },
        include: ['src'],
      }),
    )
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
        `${n.getKindName()} ${String(n.getPos())}/${String(n.getStart())}-${String(n.getEnd())} line ${String(n.getStartLineNumber())} in ${String(n.getParent()?.getKindName())} ${JSON.stringify(n.getText())}`,
    )

describe.each(Object.entries(FORMS))('a JavaScript file with %s', (form, comment) => {
  const opened = () => project(join(dir, form, 'tsconfig.json'))
  const shapes = join('src', 'shapes.js')
  const reached = (f: SourceFile): SourceFile | undefined =>
    f.getImportDeclarations()[0]?.getModuleSpecifierSourceFile()

  it('is read as ts-morph reads it by a predicate that walks to it', () => {
    let seen: string[] = []
    const walks = definePredicate<SourceFile>('import a file', (f) => {
      const to = reached(f)
      if (to !== undefined) seen = nodesOf(to)
      return to !== undefined
    })
    const found = modules(opened()).that().satisfy(walks).should().notImportFrom('**/shapes.js')
    expect(found.violations().map((v) => v.file)).toEqual([join(dir, form, 'src/uses.js')])
    const tsm = new Project({ useInMemoryFileSystem: true, compilerOptions: { allowJs: true } })
    expect(seen).toEqual(nodesOf(tsm.createSourceFile('/f.js', fileOf(comment))))
  })

  it('is judged by a condition that walks to it, and by a matcher written by hand', () => {
    const says = defineCondition<SourceFile>('import a file of no function', (files, ctx) =>
      files.flatMap((f) =>
        (reached(f)?.getFunctions() ?? []).map((fn) =>
          createViolation(fn, `declares ${String(fn.getName())}`, ctx),
        ),
      ),
    )
    const found = modules(opened()).should().satisfy(says).violations()
    expect(found.map((v) => [v.file, v.message])).toEqual([
      [join(dir, form, shapes), 'declares area'],
    ])
    const string: ExpressionMatcher = {
      description: 'a call of String',
      syntaxKinds: [SyntaxKind.CallExpression],
      matches: (n) => n.getText().startsWith('String('),
    }
    const searched = modules(opened()).should().notContain(string).violations()
    expect(searched.map((v) => v.file)).toEqual([join(dir, form, shapes)])
  })
})
