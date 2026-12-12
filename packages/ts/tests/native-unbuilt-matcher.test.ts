// A hand-written matcher, and a type read whose checker names a node, in a file holding one of the
// forms the native engine's walk declined until finding 4940: an import attribute, an import alias
// of a name, a dotted namespace name, a namespace inside a function. The walk names a matcher's
// candidates and the nodes a checker names are mapped to, so natively each such rule declined
// (`the native view of <path> is not built: <reason>`); the walk now rebuilds these forms. eess-ts
// answers every one; the expectations below are eess-ts's own answers, for a project read from its
// tsconfig on disk and for a project built by hand: a call condition's matcher, a class body's and
// a module body's (a broad one), a trivia matcher's comments, and a base class the checker names in
// such a file.
import { describe, it, expect, afterEach, beforeAll, afterAll } from 'vitest'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, basename } from 'node:path'
import { Project, SyntaxKind, type ClassDeclaration } from 'ts-morph'
import { defineCondition, type ArchViolation } from '@nielspeter/eess'
import { calls, classes, modules } from '../src/index.js'
import { project } from '../src/core/project.js'
import { createViolation } from '../src/core/violation.js'
import { resetProjectCache } from '../src/core/project.js'
import type { ArchProject } from '../src/core/project.js'
import type { ExpressionMatcher } from '../src/helpers/matchers.js'

// Each form, before a class whose code the matchers find, and a call with string arguments. UTF-16
// text (`é`) before the forms, so their spans are not their bytes.
const CLASS = (name: string): string =>
  `export class ${name} {\n  field =\n    // TODO: a real value\n    1\n  m() { return eval('x' + use('y', 'x1')) }\n}\n`
const FILES: Record<string, string> = {
  'attribute.ts': `// é\nimport data from 'some-package/data.json' with { type: 'json' }\nexport * from 'some-package' with { type: 'json' }\n${CLASS('Attributed')}`,
  'alias.ts': `// é\nnamespace Lib { export namespace Inner { export const v = 1 } }\nimport v = Lib.Inner.v\nexport const w = use('x', v)\n${CLASS('Aliased')}`,
  'dotted.ts': `// é\nnamespace A.B { export const c = eval('x2') }\n${CLASS('Dotted')}export class Base { b = 1 }\n`,
  'inner.ts': `// é\nexport function outer(): number {\n  namespace N { export const x = use('x3') }\n  return N.x\n}\n${CLASS('Inner')}`,
  'a.ts': `import { Base } from './dotted'\nexport class Derived extends Base {}\ndeclare function use(...a: unknown[]): number\n`,
}
const GLOBALS = 'declare function use(...a: unknown[]): number\n'

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-unbuilt-matcher-'))
  mkdirSync(join(dir, 'src'))
  for (const [name, text] of Object.entries(FILES)) writeFileSync(join(dir, 'src', name), text)
  writeFileSync(join(dir, 'src/globals.d.ts'), GLOBALS)
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({
      compilerOptions: { strict: true, module: 'esnext', target: 'es2022' },
      include: ['src'],
    }),
  )
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

function held(): ArchProject {
  const tsm = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: { strict: true, module: 99, target: 9 },
  })
  for (const [name, text] of Object.entries(FILES)) tsm.createSourceFile(`/src/${name}`, text)
  tsm.createSourceFile('/src/globals.d.ts', GLOBALS)
  return {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
}

/** A finding as a reader sees it: what, where, what it says, and what a baseline knows it by (its folder left out). */
const read = (vs: readonly ArchViolation[]): string[] =>
  vs
    .map(
      (v) =>
        `${v.element} ${basename(v.file)}:${String(v.line)} ${v.message} [${String(v.identity).replace(/::[^:]*\/src\//, '::/src/')}]`,
    )
    .sort()

/** What each matcher and type read answers, read as an adopter reads it. */
function answers(p: ArchProject): Record<string, string[]> {
  const stringWithX: ExpressionMatcher = {
    description: 'a string holding x',
    syntaxKinds: [SyntaxKind.StringLiteral],
    matches: (node) => node.getText().includes('x'),
  }
  const evalCall: ExpressionMatcher = {
    description: 'an eval call',
    syntaxKinds: [SyntaxKind.CallExpression],
    matches: (node) => node.getText().startsWith('eval('),
  }
  const broad: ExpressionMatcher = {
    description: 'code naming eval',
    matches: (node) => node.getText().includes('eval('),
  }
  const todo: ExpressionMatcher = {
    description: 'TODO on a numeric literal',
    syntaxKinds: [SyntaxKind.NumericLiteral],
    matches: (node) => node.getLeadingCommentRanges().some((r) => r.getText().includes('TODO')),
    matchedTriviaPositions: (node) =>
      node
        .getLeadingCommentRanges()
        .filter((r) => r.getText().includes('TODO'))
        .map((r) => r.getPos()),
  }
  const baseRead = defineCondition<ClassDeclaration>('reads its base class', (cs, ctx) =>
    cs.map((c) => {
      const base = c.getBaseClass()
      return createViolation(
        c,
        `${String(base?.getName())} ${String(base?.getSourceFile().getBaseName())} ${String(base?.getStart())}-${String(base?.getEnd())} ${String(base?.getKindName())}`,
        ctx,
      )
    }),
  )
  return {
    callArguments: read(calls(p).should().notHaveArgumentContaining(stringWithX).violations()),
    callArgumentsAny: read(calls(p).should().haveArgumentContaining(stringWithX).violations()),
    classBody: read(classes(p).should().notContain(evalCall).violations()),
    classBodyAny: read(classes(p).should().contain(evalCall).violations()),
    moduleBody: read(modules(p).should().notContain(broad).violations()),
    moduleBodyAny: read(modules(p).should().contain(broad).violations()),
    trivia: read(classes(p).should().notContain(todo).violations()),
    baseClass: read(
      classes(p).that().resideInFile('**/a.ts').should().satisfy(baseRead).violations(),
    ),
  }
}

// eess-ts's own answers (stock eess-ts 8595143, both projects alike), but for a class body finding's
// line: the read's, not the class's (bug 0304, fixed in the native release).
const EXPECTED: Record<string, string[]> = {
  callArguments: [
    'eval alias.ts:9 eval argument contains a string holding x at line 9 [call-argument::/src/alias.ts::Aliased.m::eval :: a string holding x#1]',
    'eval alias.ts:9 eval argument contains a string holding x at line 9 [call-argument::/src/alias.ts::Aliased.m::eval :: a string holding x#2]',
    'eval attribute.ts:8 eval argument contains a string holding x at line 8 [call-argument::/src/attribute.ts::Attributed.m::eval :: a string holding x#1]',
    'eval attribute.ts:8 eval argument contains a string holding x at line 8 [call-argument::/src/attribute.ts::Attributed.m::eval :: a string holding x#2]',
    'eval dotted.ts:2 eval argument contains a string holding x at line 2 [call-argument::/src/dotted.ts::StringLiteral::eval :: a string holding x#1]',
    'eval dotted.ts:7 eval argument contains a string holding x at line 7 [call-argument::/src/dotted.ts::Dotted.m::eval :: a string holding x#1]',
    'eval dotted.ts:7 eval argument contains a string holding x at line 7 [call-argument::/src/dotted.ts::Dotted.m::eval :: a string holding x#2]',
    'eval inner.ts:10 eval argument contains a string holding x at line 10 [call-argument::/src/inner.ts::Inner.m::eval :: a string holding x#1]',
    'eval inner.ts:10 eval argument contains a string holding x at line 10 [call-argument::/src/inner.ts::Inner.m::eval :: a string holding x#2]',
    'use alias.ts:4 use argument contains a string holding x at line 4 [call-argument::/src/alias.ts::StringLiteral::use :: a string holding x#1]',
    'use alias.ts:9 use argument contains a string holding x at line 9 [call-argument::/src/alias.ts::Aliased.m::use :: a string holding x#1]',
    'use attribute.ts:8 use argument contains a string holding x at line 8 [call-argument::/src/attribute.ts::Attributed.m::use :: a string holding x#1]',
    'use dotted.ts:7 use argument contains a string holding x at line 7 [call-argument::/src/dotted.ts::Dotted.m::use :: a string holding x#1]',
    'use inner.ts:10 use argument contains a string holding x at line 10 [call-argument::/src/inner.ts::Inner.m::use :: a string holding x#1]',
    'use inner.ts:3 use argument contains a string holding x at line 3 [call-argument::/src/inner.ts::outer::use :: a string holding x#1]',
  ],
  callArgumentsAny: [],
  classBody: [
    'Aliased alias.ts:9 Aliased contains an eval call at line 9 [class-body::/src/alias.ts::Aliased.m::an eval call#1]',
    'Attributed attribute.ts:8 Attributed contains an eval call at line 8 [class-body::/src/attribute.ts::Attributed.m::an eval call#1]',
    'Dotted dotted.ts:7 Dotted contains an eval call at line 7 [class-body::/src/dotted.ts::Dotted.m::an eval call#1]',
    'Inner inner.ts:10 Inner contains an eval call at line 10 [class-body::/src/inner.ts::Inner.m::an eval call#1]',
  ],
  classBodyAny: [
    'Base dotted.ts:9 Base does not contain an eval call [undefined]',
    'Derived a.ts:2 Derived does not contain an eval call [undefined]',
  ],
  moduleBody: [
    'Aliased.m alias.ts:9 Aliased.m contains code naming eval at line 9 [module-body::/src/alias.ts::Aliased.m::code naming eval#1]',
    'Attributed.m attribute.ts:8 Attributed.m contains code naming eval at line 8 [module-body::/src/attribute.ts::Attributed.m::code naming eval#1]',
    'Dotted.m dotted.ts:7 Dotted.m contains code naming eval at line 7 [module-body::/src/dotted.ts::Dotted.m::code naming eval#1]',
    'Inner.m inner.ts:10 Inner.m contains code naming eval at line 10 [module-body::/src/inner.ts::Inner.m::code naming eval#1]',
    'dotted.ts dotted.ts:2 dotted.ts contains code naming eval at line 2 [module-body::/src/dotted.ts::CallExpression::code naming eval#1]',
  ],
  moduleBodyAny: [
    'a.ts a.ts:1 a.ts does not contain code naming eval [undefined]',
    'globals.d.ts globals.d.ts:1 globals.d.ts does not contain code naming eval [undefined]',
  ],
  trivia: [
    'Aliased alias.ts:7 Aliased contains TODO on a numeric literal at line 7 [class-body::/src/alias.ts::Aliased.field::TODO on a numeric literal#1]',
    'Attributed attribute.ts:6 Attributed contains TODO on a numeric literal at line 6 [class-body::/src/attribute.ts::Attributed.field::TODO on a numeric literal#1]',
    'Dotted dotted.ts:5 Dotted contains TODO on a numeric literal at line 5 [class-body::/src/dotted.ts::Dotted.field::TODO on a numeric literal#1]',
    'Inner inner.ts:8 Inner contains TODO on a numeric literal at line 8 [class-body::/src/inner.ts::Inner.field::TODO on a numeric literal#1]',
  ],
  baseClass: ['Derived a.ts:2 Base dotted.ts 161-188 ClassDeclaration [undefined]'],
}

describe('a hand-written matcher or a checker naming a node in a file of a form the native walk declined until finding 4940', () => {
  it('is answered as eess-ts answers it, over a project read from its tsconfig', () => {
    expect(answers(project(join(dir, 'tsconfig.json')))).toEqual(EXPECTED)
  })

  it('is answered as eess-ts answers it, over a project built by hand', () => {
    expect(answers(held())).toEqual(EXPECTED)
  })
})
