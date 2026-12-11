// `select()` and `subjects()` of elements in a file the native engine's walk does not rebuild (a
// directive in a namespace inside a function, a form its walk refuses by name): natively each such
// element is handed by its span and found in the project's own ts-morph source file (finding 4923).
// eess-ts answers every one; the expectations below are eess-ts's own answers, for a project read
// from its tsconfig on disk and for a project built by hand, beside a file the walk does rebuild.
import { describe, it, expect, afterEach, beforeAll, afterAll } from 'vitest'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type Node } from 'ts-morph'
import { calls, classes, functions, jsxElements, modules, project, types } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'
import type { ArchProject } from '../src/core/project.js'

// A directive in a namespace inside a function: a form the engine's walk does not rebuild (since
// finding 4940 it rebuilds the namespace itself; the directive it still declines). UTF-16 text
// (`é`, `😀`) before the elements, so their spans are not their bytes.
const UNBUILT =
  '// é 😀\nexport function outer() { namespace N { "use strict"; y; z } h(1) }\n' +
  '/** doc */\n@dec() export class K { m() { return g() } }\nexport type T = { a: 1 };\ninterface I {}\n' +
  'export const v = async () => <div a="1"><span/></div>\nconst o = { k() { return 2 } }\n'
const BUILT = 'export function f() { k() }\n'

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-unbuilt-view-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/n.tsx'), UNBUILT)
  writeFileSync(join(dir, 'src/a.ts'), BUILT)
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { jsx: 'preserve', strict: true }, include: ['src'] }),
  )
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

function held(): ArchProject {
  const tsm = new Project({ useInMemoryFileSystem: true, compilerOptions: { jsx: 1 } })
  tsm.createSourceFile('/src/n.tsx', UNBUILT)
  tsm.createSourceFile('/src/a.ts', BUILT)
  return {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
}

/** A node as a reader sees it: its kind, its span and its text. */
const seen = (n: Node): string =>
  `${n.getKindName()} ${String(n.getStart())}-${String(n.getEnd())} ${n.getText().slice(0, 24)}`
const base = (n: Node): string => n.getSourceFile().getBaseName()

/** What each builder's `subjects()` and `select()` hand, read as an adopter's function reads them. */
function answers(p: ArchProject): Record<string, unknown> {
  const identify = (name: string): { name: string } => ({ name })
  return {
    calls: calls(p)
      .subjects()
      .map((c) => [
        c.getName(),
        base(c.getNode()),
        seen(c.getNode()),
        c.getArguments().map((a) => a.getText()),
      ]),
    callsSelect: calls(p)
      .select({
        label: 'call',
        identify: (c) =>
          identify(`${base(c.getNode())}:${String(c.getStartLineNumber())}:${c.getName() ?? ''}`),
      })
      .elements.map((c) => c.getNode().getText()),
    functions: functions(p)
      .subjects()
      .map((f) => [
        f.getName(),
        base(f.getNode()),
        seen(f.getNode()),
        f.getBody()?.getKindName() ?? null,
        f.isExported(),
        f.isAsync(),
        f.getScope(),
        f.getParameters().length,
        f.getStartLineNumber(),
      ]),
    classes: classes(p)
      .subjects()
      .map((c) => [base(c), seen(c), c.getName()]),
    classesSelect: classes(p)
      .select({ label: 'class', identify: (c) => identify(c.getName() ?? '') })
      .elements.map((c) => c.getName()),
    types: types(p)
      .subjects()
      .map((t) => [base(t), seen(t)]),
    modules: modules(p)
      .subjects()
      .map((m) => [base(m), m.getStatements().length]),
    jsx: jsxElements(p)
      .subjects()
      .map((j) => [
        j.getName(),
        j.getAttributeNames(),
        j.hasChildren(),
        base(j.getNode()),
        seen(j.getNode()),
      ]),
  }
}

// eess-ts's own answers (stock eess-ts 8595143, both projects alike).
const EXPECTED = {
  calls: [
    ['k', 'a.ts', 'CallExpression 22-25 k()', []],
    ['h', 'n.tsx', 'CallExpression 69-73 h(1)', ['1']],
    ['dec', 'n.tsx', 'CallExpression 88-93 dec()', []],
    ['g', 'n.tsx', 'CallExpression 124-127 g()', []],
  ],
  callsSelect: ['k()', 'h(1)', 'dec()', 'g()'],
  functions: [
    [
      'f',
      'a.ts',
      'FunctionDeclaration 0-27 export function f() { k(',
      'Block',
      true,
      false,
      'public',
      0,
      1,
    ],
    [
      'outer',
      'n.tsx',
      'FunctionDeclaration 8-75 export function outer() ',
      'Block',
      true,
      false,
      'public',
      0,
      2,
    ],
    [
      'v',
      'n.tsx',
      'VariableDeclaration 186-226 v = async () => <div a="',
      'JsxElement',
      true,
      true,
      'public',
      0,
      7,
    ],
    [
      'K.m',
      'n.tsx',
      'MethodDeclaration 111-129 m() { return g() }',
      'Block',
      true,
      false,
      'public',
      0,
      4,
    ],
  ],
  classes: [['n.tsx', 'ClassDeclaration 87-131 @dec() export class K { ', 'K']],
  classesSelect: ['K'],
  types: [
    ['n.tsx', 'InterfaceDeclaration 158-172 interface I {}'],
    ['n.tsx', 'TypeAliasDeclaration 132-157 export type T = { a: 1 }'],
  ],
  modules: [
    ['a.ts', 1],
    ['n.tsx', 6],
  ],
  jsx: [
    ['div', ['a'], true, 'n.tsx', 'JsxElement 202-226 <div a="1"><span/></div>'],
    ['span', [], false, 'n.tsx', 'JsxSelfClosingElement 213-220 <span/>'],
  ],
}

describe('a selection in a file the native walk does not rebuild (finding 4923)', () => {
  it('hands each element as eess-ts does, over a project read from its tsconfig', () => {
    expect(answers(project(join(dir, 'tsconfig.json')))).toEqual(EXPECTED)
  })

  it('hands each element as eess-ts does, over a project built by hand', () => {
    expect(answers(held())).toEqual(EXPECTED)
  })
})
