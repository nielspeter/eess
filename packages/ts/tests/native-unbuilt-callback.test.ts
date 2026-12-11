// A hand-written function called back with an element of a file the native engine's walk does not
// rebuild (a directive in a namespace inside a function, a form its walk refuses by name): natively
// each such element is handed by its span and found in the project's own ts-morph source file, as a selection's
// is (finding 4931). eess-ts answers every one; the expectations below are eess-ts's own answers, for
// a project read from its tsconfig on disk and for a project built by hand, beside a file the walk
// does rebuild: a condition's `evaluate`, a predicate's `test`, and the checker's type reads (a
// function's return type, `noAnyProperties()`'s property types).
import { describe, it, expect, afterEach, beforeAll, afterAll } from 'vitest'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, basename } from 'node:path'
import { Project, type Node, type ClassDeclaration, type SourceFile } from 'ts-morph'
import { definePredicate, defineCondition, type ArchViolation } from '@nielspeter/eess'
import { classes, functions, modules, project } from '../src/index.js'
import { createViolation } from '../src/core/violation.js'
import { noAnyProperties } from '../src/rules/typescript.js'
import { resetProjectCache } from '../src/core/project.js'
import type { ArchProject } from '../src/core/project.js'
import type { ArchFunction } from '../src/models/arch-function.js'

// A directive in a namespace inside a function: a form the engine's walk does not rebuild (since
// finding 4940 it rebuilds the namespace itself; the directive it still declines). UTF-16 text
// (`é`, `😀`) before the elements, so their spans are not their bytes.
const UNBUILT =
  '// é 😀\nexport function outer(): string { namespace N { "use strict"; y; z } return String(N.x) }\n' +
  '/** doc */\nexport class K { p: any = 1; q = 2; m(): number { return this.q } }\n' +
  'export const v = async (s: string) => s\n'
const BUILT = 'export function f(): string { return "" }\nexport class A { r: any }\n'

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-unbuilt-callback-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/n.ts'), UNBUILT)
  writeFileSync(join(dir, 'src/a.ts'), BUILT)
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
  )
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

function held(): ArchProject {
  const tsm = new Project({ useInMemoryFileSystem: true, compilerOptions: { strict: true } })
  tsm.createSourceFile('/src/n.ts', UNBUILT)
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
/** A finding as a reader sees it: what, where, and what it says. */
const read = (vs: readonly ArchViolation[]): string[] =>
  vs.map((v) => `${v.element} ${basename(v.file)}:${String(v.line)} ${v.message}`)

/** What each hand-written function is called back with, read as an adopter's function reads it. */
function answers(p: ArchProject): Record<string, unknown> {
  const classRead = defineCondition<ClassDeclaration>('reads each class', (cs, ctx) =>
    cs.map((c) =>
      createViolation(
        c,
        `${seen(c)} ${String(c.getProperties().length)} ${c.getSourceFile().getBaseName()}`,
        ctx,
      ),
    ),
  )
  const moduleRead = defineCondition<SourceFile>('reads each module', (ms, ctx) =>
    ms.map((m) =>
      createViolation(m, `${m.getBaseName()} ${String(m.getStatements().length)}`, ctx),
    ),
  )
  const functionRead = defineCondition<ArchFunction>('reads each function', (fs, ctx) =>
    fs.map((f) =>
      createViolation(
        f.getNode(),
        `${String(f.getName())} ${seen(f.getNode())} ${String(f.getBody()?.getKindName())} ${String(f.isAsync())} ${String(f.getParameters().length)}`,
        ctx,
      ),
    ),
  )
  const tested: string[] = []
  const named = definePredicate<ArchFunction>('is tested', (f) => {
    tested.push(`${String(f.getName())} ${seen(f.getNode())}`)
    return f.getName() !== 'f'
  })
  const classTested: string[] = []
  const hasQ = definePredicate<ClassDeclaration>('has q', (c) => {
    classTested.push(seen(c))
    return c.getProperty('q') !== undefined
  })
  const out = {
    classes: read(classes(p).should().satisfy(classRead).violations()),
    modules: read(modules(p).should().satisfy(moduleRead).violations()),
    functions: read(functions(p).should().satisfy(functionRead).violations()),
    predicate: read(functions(p).that().satisfy(named).should().satisfy(functionRead).violations()),
    classPredicate: read(classes(p).that().satisfy(hasQ).should().satisfy(classRead).violations()),
    returnType: read(
      functions(p).that().haveReturnType('string').should().satisfy(functionRead).violations(),
    ),
    anyProperties: read(classes(p).should().satisfy(noAnyProperties()).violations()),
  }
  // Which elements each predicate was asked of; not how often (eess-ts asks each twice).
  return {
    ...out,
    tested: [...new Set(tested)].sort(),
    classTested: [...new Set(classTested)].sort(),
  }
}

// eess-ts's own answers (stock eess-ts 8595143, both projects alike).
const EXPECTED = {
  classes: [
    'A a.ts:2 ClassDeclaration 42-67 export class A { r: any  1 a.ts',
    'K n.ts:4 ClassDeclaration 109-176 export class K { p: any  2 n.ts',
  ],
  modules: ['SourceFile a.ts:1 a.ts 2', 'SourceFile n.ts:2 n.ts 3'],
  functions: [
    'f a.ts:1 f FunctionDeclaration 0-41 export function f(): str Block false 0',
    'outer n.ts:2 outer FunctionDeclaration 8-97 export function outer(): Block false 0',
    'v n.ts:5 v VariableDeclaration 190-216 v = async (s: string) => Identifier true 1',
    'm n.ts:4 K.m MethodDeclaration 145-174 m(): number { return thi Block false 0',
  ],
  predicate: [
    'outer n.ts:2 outer FunctionDeclaration 8-97 export function outer(): Block false 0',
    'v n.ts:5 v VariableDeclaration 190-216 v = async (s: string) => Identifier true 1',
    'm n.ts:4 K.m MethodDeclaration 145-174 m(): number { return thi Block false 0',
  ],
  classPredicate: ['K n.ts:4 ClassDeclaration 109-176 export class K { p: any  2 n.ts'],
  returnType: [
    'f a.ts:1 f FunctionDeclaration 0-41 export function f(): str Block false 0',
    'outer n.ts:2 outer FunctionDeclaration 8-97 export function outer(): Block false 0',
    'v n.ts:5 v VariableDeclaration 190-216 v = async (s: string) => Identifier true 1',
  ],
  anyProperties: [
    "r a.ts:2 A.r is typed as 'any' — use a specific type or 'unknown'",
    "p n.ts:4 K.p is typed as 'any' — use a specific type or 'unknown'",
  ],
  tested: [
    'K.m MethodDeclaration 145-174 m(): number { return thi',
    'f FunctionDeclaration 0-41 export function f(): str',
    'outer FunctionDeclaration 8-97 export function outer():',
    'v VariableDeclaration 190-216 v = async (s: string) =>',
  ],
  classTested: [
    'ClassDeclaration 109-176 export class K { p: any ',
    'ClassDeclaration 42-67 export class A { r: any ',
  ],
}

describe('a hand-written function called back with an element in a file the native walk does not rebuild (finding 4931)', () => {
  it('is handed each element as eess-ts hands it, over a project read from its tsconfig', () => {
    expect(answers(project(join(dir, 'tsconfig.json')))).toEqual(EXPECTED)
  })

  it('is handed each element as eess-ts hands it, over a project built by hand', () => {
    expect(answers(held())).toEqual(EXPECTED)
  })
})
