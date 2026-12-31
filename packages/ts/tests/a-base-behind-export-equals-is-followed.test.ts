import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, relative, resolve } from 'node:path'
import { spawnSync } from 'node:child_process'
import { pathToFileURL } from 'node:url'
import { Node, Project, type ClassDeclaration, type ExpressionWithTypeArguments } from 'ts-morph'
import { classes, project } from '../src/index.js'
import { noAnyProperties } from '../src/rules/typescript.js'
import type { ArchProject } from '../src/index.js'

/**
 * Bug 1191: `extend()` and `implement()` followed a base through `export` declarations alone. Behind an
 * `export =`, as the types of React have it, in a namespace, or by a name that is another name, the walk of ADR-017 ended in silence: `extend('Component')` was green over
 * `class A extends React.PureComponent`. What is expected is what ts-morph's `getBaseClass()` and the type of
 * an `implements` clause say, at each level by the text and by the name it leads to.
 */
const DECLARED = 'class Root {}\nclass Base extends Root {}\n'
const NAMESPACE = `namespace N {
  export class Root {}
  export class Base extends Root {}
  export interface Top {}
  export interface Props<T = 1> extends Top {}
  export type Alias<T> = Props<T>
  class Hidden extends Root {}
}
export = N
`
const equals = { 'n.ts': `${DECLARED}export = Base\n` }
const space = { 'n.ts': NAMESPACE }
/** `X` and `P`, each a type and a value. */
const TYPE_AND_VALUE =
  'class Root {}\nclass Other extends Root {}\ninterface Top {}\ninterface Props extends Top {}\ninterface X extends Props {}\nconst X = Other\ntype P = Props\nconst P = Other\n'
const module = { 'n.ts': 'export class Root {}\nexport class Base extends Root {}\n' }

/** Two files behind one, the first without `Base`. */
const barrel = {
  ...module,
  's.ts': 'export const s = 1\n',
  'i.ts': "export * from './s'\nexport * from './n'\n",
}
/** A file that names a base, the files that it is in, and each name that selects a class of it. */
const FORMS: [string, Record<string, string>, string, string][] = [
  // `export = Base`, a class
  ['a.ts', equals, "import X from './n'\nclass A extends X {}", 'Root:A Base:A X:A'],
  ['a.ts', equals, "import X = require('./n')\nclass A extends X {}", 'Root:A Base:A X:A'],
  ['a.ts', equals, "import * as X from './n'\nclass A extends X {}", 'Root:A Base:A X:A'],
  // `export = N`, a namespace, as `@types/react` is
  [
    'a.ts',
    space,
    "import n = require('./n')\nclass A extends n.Base {}\nclass B implements n.Props {}",
    'Root:A Base:A Top:B Props:B',
  ],
  [
    'a.ts',
    space,
    "import { Base as X, Props as P } from './n'\nclass A extends X {}\nclass B implements P {}",
    'Root:A Base:A Top:B Props:B X:A P:B',
  ],
  [
    'a.ts',
    space,
    "import * as n from './n'\nclass A extends n.Base {}\nclass B implements n.Alias<1> {}",
    'Root:A Base:A Top:B Props:B',
  ],
  [
    'a.ts',
    space,
    "import n from './n'\nclass A extends n.Base {}\nclass B implements n.Props<2> {}",
    'Root:A Base:A Top:B Props:B',
  ],
  // One that the namespace does not export is no base.
  ['a.ts', space, "import { Hidden as X } from './n'\nclass A extends X {}", 'X:A'],
  [
    'a.ts',
    { ...space, 'm.ts': "import n = require('./n')\nexport = n\n" },
    "import { Base as X } from './m'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    { ...module, 'm.ts': "import * as n from './n'\nexport = n\n" },
    "import { Base as X } from './m'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    { 'n.ts': 'namespace N { export namespace M { export class Base {} } }\nexport = N.M\n' },
    "import { Base as X } from './n'\nclass A extends X {}",
    'Base:A X:A',
  ],
  [
    'a.ts',
    { 'n.ts': 'class Base {}\nnamespace Base { export class X extends Base {} }\nexport = Base\n' },
    "import n = require('./n')\nclass A extends n {}\nclass B extends n.X {}",
    'Base:A,B X:B',
  ],
  [
    'a.ts',
    {
      'n.d.ts':
        'declare namespace N {\n  class Base {}\n  export { Base as X }\n  export import P = N.X\n}\nexport = N\n',
    },
    "import { X, P } from './n'\nclass A extends X {}\nclass B extends P {}",
    'Base:A,B X:A P:B',
  ],
  // A namespace of the file, or of a module
  [
    'a.ts',
    {},
    'namespace N.M { export class Base {} export interface Props {} }\nclass A extends N.M.Base {}\nclass B implements N.M.Props {}',
    'Base:A Props:B',
  ],
  [
    'a.ts',
    {},
    'namespace M { export class Root {} export class X extends Root {} }\nnamespace N { export class Base {} export class X extends Base {} }\nclass A extends N.X {}\nclass B extends M.X {}',
    'Root:B,X Base:A,X X:A,B',
  ],
  [
    'a.ts',
    {},
    'namespace N { export class Root {} export class Base extends Root {} }\nnamespace N { export class A extends Base {} }',
    'Root:A,Base Base:A',
  ],
  [
    'a.ts',
    {
      ...module,
      'm.ts': "import * as n from './n'\nexport { n as N }\nexport * as M from './n'\n",
    },
    "import { N, M } from './m'\nclass A extends N.Base {}\nclass B extends M.Base {}",
    'Root:A,B Base:A,B',
  ],
  // A name that is another name
  [
    'a.ts',
    module,
    "import * as n from './n'\nimport X = n.Base\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    module,
    "import * as n from './n'\nconst X = n.Base\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    module,
    "const { Base: X } = await import('./n')\nclass A extends X {}\nexport {}",
    'Root:A Base:A X:A',
  ],
  // What TypeScript declares for a class that extends a call
  [
    'a.ts',
    {
      'n.d.ts':
        'declare class Root {}\ndeclare class Base extends Root {}\ndeclare const Base_1: (new (...args: any[]) => Other) & typeof Base\ninterface Other {}\nexport declare class X extends Base_1 {}\n',
    },
    "import { X } from './n'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  // A `default` that the value itself has
  [
    'a.ts',
    {
      'n.d.ts':
        'declare namespace Other {\n  export { Base as default }\n}\ndeclare class Base {}\ndeclare class Other extends Base {}\nexport = Other\n',
    },
    "import X from './n'\nclass A extends X {}\nclass B implements X {}",
    'Base:A,B X:A,B',
  ],
  // An alias is the type it names, and not the name it is written by
  [
    'a.ts',
    { ...space, 'm.ts': "export type P<T> = import('./n').Props<T>\n" },
    "import type { P as Q } from './m'\nclass A implements Q<1> {}",
    'Top:A Props:A',
  ],
  [
    'a.ts',
    { ...space, 'm.ts': "import { Props as X } from './n'\nexport type P = X\n" },
    "import type { P as Q } from './m'\nclass A implements Q {}",
    'Top:A Props:A',
  ],
  // A type and a value of one name: `implements` and an interface's `extends` read the type, `class … extends` the value
  [
    'a.ts',
    {},
    `${TYPE_AND_VALUE}class A implements X {}\nclass B extends X {}\nclass C implements P {}\nclass D extends P {}`,
    'Root:B,D,Other Other:B,D Top:A,C Props:A,C X:A,B P:C,D',
  ],
  [
    'a.ts',
    { 'n.ts': `${TYPE_AND_VALUE}export { X, P }\n` },
    "import { X as Y, P as Q } from './n'\nclass A implements Y {}\nclass B extends Y {}\nclass C implements Q {}\nclass D extends Q {}",
    'Root:B,D Other:B,D Top:A,C Props:A,C X:A',
  ],
  [
    'a.ts',
    {},
    `${TYPE_AND_VALUE}interface Y extends X {}\nclass A implements Y {}\ninterface B extends X {}\nclass B {}`,
    'Root:Other Top:A Props:A X:A',
  ],
  [
    'a.ts',
    {},
    `${TYPE_AND_VALUE}namespace N { export const Base = Other }\nnamespace N { export interface Base extends Top {} }\nclass A implements N.Base {}\nclass B extends N.Base {}`,
    'Root:B,Other Base:A Other:B Top:A',
  ],
  // The same with the interface first, which is no answer where a class is asked for
  [
    'a.ts',
    {},
    `${TYPE_AND_VALUE}namespace N { export interface Base extends Top {} }\nnamespace N { export const Base = Other }\nclass A implements N.Base {}\nclass B extends N.Base {}`,
    'Root:B,Other Base:A Other:B Top:A',
  ],
  // What one star has not is no answer for the barrel, nor the barrel's for the star
  [
    'a.ts',
    barrel,
    "import { Base } from './i'\nimport { Base as X } from './s'\nclass A extends Base {}\nclass B extends X {}",
    'Root:A Base:A X:B',
  ],
  [
    'a.ts',
    barrel,
    "import { Base } from './i'\nimport { Base as X } from './s'\nclass B extends X {}\nclass A extends Base {}",
    'Root:A Base:A X:B',
  ],
  // An `export *` beside an `export =` (error 2309) is not asked for a name that the `export =` has
  [
    'a.ts',
    {
      ...module,
      'm.d.ts':
        "declare namespace N { namespace P { const Base: number } }\nexport = N.P\nexport * from './n'\n",
    },
    "import { Base as X } from './m'\nclass A extends X {}",
    'X:A',
  ],
  // One name of one module, read as a value and as a type of the same class
  [
    'a.ts',
    {
      'n.ts':
        'interface Props {}\nclass Other implements Props {}\ninterface Top {}\ninterface X extends Top {}\nconst X = Other\nexport { X }\n',
    },
    "import { X } from './n'\nclass A extends X implements X {}",
    'Other:A Top:A Props:A X:A',
  ],
  // What another block of a namespace exports is nearer than what the file has by that name
  [
    'a.ts',
    module,
    "import { Base } from './n'\nclass Other {}\nnamespace N { export class Base extends Other {} }\nnamespace N { export class A extends Base {} }",
    'Base:A Other:A,Base',
  ],
  // A type of that name is no value, and the class of the file is the base
  [
    'a.ts',
    {},
    'class Root {}\ninterface Top {}\nclass X extends Root {}\nnamespace N { export interface X extends Top {} }\nnamespace N { export class A extends X {}\nexport class B implements X {} }',
    'Root:A,X Top:B X:A,B',
  ],
  // Two aliases of each other
  ['a.ts', {}, 'type P = Q\ntype Q = P\nclass A implements P {}', 'P:A'],
]
const NAMES = ['Root', 'Base', 'Other', 'Top', 'Props', 'X', 'P']

const INDEX = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href

let dir = ''
beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-1191-')))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const OPTIONS = {
  module: 'esnext',
  target: 'es2022',
  moduleResolution: 'node10',
  allowJs: true,
  esModuleInterop: true,
  types: [],
}
function write(at: string, files: Record<string, string>): string {
  const config = JSON.stringify({ compilerOptions: OPTIONS, include: ['*.ts', '*.js'] })
  for (const [name, text] of Object.entries({ ...files, 'tsconfig.json': config })) {
    mkdirSync(dirname(join(at, name)), { recursive: true })
    writeFileSync(join(at, name), text)
  }
  return join(at, 'tsconfig.json')
}

/** Each name, with the classes of the file that `extend(name)` or `implement(name)` selects. */
function selected(p: ArchProject, file: string, names: string[]): string {
  const of = names.map((name) => {
    const that = () => classes(p).that().resideInFile(`**/${file}`).and()
    const found = [that().extend(name), that().implement(name)].flatMap((rule) =>
      rule.should().notExist().violations(),
    )
    return [name, found.map((v) => v.element)] as const
  })
  return shown(of)
}
const shown = (of: (readonly [string, string[]])[]) =>
  of
    .filter(([, found]) => found.length > 0)
    .map(([name, found]) => `${name}:${[...new Set(found)].sort().join(',')}`)
    .join(' ')

/** The same of ts-morph, as ADR-017 has the walk. */
function checked(p: Project, file: string, names: string[]): string {
  const named = (clause: ExpressionWithTypeArguments, name: string) =>
    clause.getExpression().getText() === name || clause.getType().getSymbol()?.getName() === name
  const reaches = (clauses: ExpressionWithTypeArguments[], name: string): boolean =>
    clauses.some((clause) => {
      const declared = clause.getType().getSymbol()?.getDeclarations() ?? []
      const parents = declared.filter((d) => Node.isInterfaceDeclaration(d))
      return named(clause, name) || parents.some((i) => reaches(i.getExtends(), name))
    })
  const chain = (c: ClassDeclaration | undefined): ClassDeclaration[] =>
    c === undefined ? [] : [c, ...chain(c.getBaseClass())]
  const holds = (c: ClassDeclaration, name: string) =>
    chain(c).some(
      (k) =>
        k.getExtends()?.getExpression().getText() === name ||
        k.getBaseClass()?.getName() === name ||
        reaches(k.getImplements(), name),
    )
  const own = p.getSourceFileOrThrow((f) => f.getBaseName() === file)
  const all = own.getDescendants().filter((n) => Node.isClassDeclaration(n))
  return shown(
    names.map((name) => [name, all.filter((c) => holds(c, name)).map((c) => c.getName() ?? '')]),
  )
}

describe('a base is followed as TypeScript follows it', () => {
  it.each(FORMS.map((form, i) => [i, ...form] as const))(
    '%i. %s',
    (i, name, files, text, expected) => {
      const config = write(join(dir, String(i)), { ...files, [name]: `${text}\n` })
      expect(checked(new Project({ tsConfigFilePath: config }), name, NAMES)).toBe(expected)
      expect(selected(project(config), name, NAMES), text).toBe(expected)
    },
  )

  it('in a project held in memory', () => {
    for (const [name, files, text, expected] of FORMS) {
      const tsm = new Project({
        useInMemoryFileSystem: true,
        compilerOptions: {
          module: 99,
          target: 9,
          moduleResolution: 2,
          allowJs: true,
          esModuleInterop: true,
        },
      })
      for (const [file, of] of Object.entries({ ...files, [name]: `${text}\n` }))
        tsm.createSourceFile(`/${file}`, of)
      const held = {
        tsConfigPath: '/tsconfig.json',
        _project: tsm,
        getSourceFiles: () => tsm.getSourceFiles(),
      }
      expect(selected(held, name, NAMES), text).toBe(expected)
    }
  })

  it('a rule that asks for a base is met by it', () => {
    const config = write(join(dir, 'condition'), {
      ...space,
      'a.ts': "import n from './n'\nexport class A extends n.Base {}\n",
    })
    const a = () => classes(project(config)).that().resideInFile('**/a.ts').should()
    expect(
      a()
        .extend('Root')
        .violations()
        .map((v) => v.message),
    ).toEqual([])
    expect(
      a()
        .extend('Other')
        .violations()
        .map((v) => v.message),
    ).toEqual([expect.stringContaining('A')])
  })
})

describe('a base that is not found ends the walk', () => {
  /** Files that lead to each other, and what holds the name in the end. */
  const ring = (count: number, text: (i: number, others: string[]) => string) => {
    const all = Array.from({ length: count }, (_, i) => `s${String(i)}`)
    return Object.fromEntries(
      all.map((own, i) => [
        `${own}.ts`,
        text(
          i,
          all.filter((o) => o !== own),
        ),
      ]),
    )
  }
  const stars = (of: string[]) => of.map((o) => `export * from './${o}'\n`).join('')
  /** Files that hand on each other, the last of them also what holds the names. */
  const last = (count: number) =>
    ring(count, (i, others) => stars(i === count - 1 ? [...others, 'v'] : others))
  /** `Mixed` is a value and no class. `Base` is a class, which stands after the files of the ring. */
  const VALUES =
    'class Root { r = 1 }\nclass Other { o = 1 }\nexport class Base extends Root {}\nexport const Mixed = Math.random() > 1 ? Root : Other\n'
  const RINGS: Record<string, Record<string, string>> = {
    'files that hand on their own barrel': {
      ...ring(8, () => "export * from './index'\n"),
      'index.ts': `${stars(Array.from({ length: 8 }, (_, i) => `s${String(i)}`))}export * from './v'\n`,
      'v.ts': VALUES,
    },
    'barrels that hand on each other': {
      ...ring(8, (_, others) => stars(others)),
      'index.ts': stars(['s0', 'v']),
      'v.ts': VALUES,
    },
    'barrels that hand on each other, the class behind the last': {
      ...last(8),
      'index.ts': stars(['s0']),
      'v.ts': VALUES,
    },
    'forty barrels that hand on each other, the class behind the last': {
      ...last(40),
      'index.ts': stars(['s0']),
      'v.ts': VALUES,
    },
    'files that hand on their own barrel, the class behind one more': {
      ...ring(12, () => "export * from './index'\n"),
      'index.ts': stars([...Array.from({ length: 12 }, (_, i) => `s${String(i)}`), 't']),
      't.ts': stars(['v']),
      'v.ts': VALUES,
    },
    'a chain of barrels to a file, and the file itself after it': {
      ...Object.fromEntries(
        Array.from({ length: 1200 }, (_, i) => [
          `p${String(i)}.ts`,
          `export const p${String(i)} = 1\n`,
        ]),
      ),
      ...Object.fromEntries(
        Array.from({ length: 29 }, (_, i) => [
          `c${String(i)}.ts`,
          stars([i < 28 ? `c${String(i + 1)}` : 'mid']),
        ]),
      ),
      'index.ts': stars([...Array.from({ length: 1200 }, (_, i) => `p${String(i)}`), 'c0', 'mid']),
      'mid.ts': stars(['mid2']),
      'mid2.ts': stars(['v']),
      'v.ts': VALUES,
    },
    'a chain of three hundred barrels': {
      ...Object.fromEntries(
        Array.from({ length: 300 }, (_, i) => [
          `c${String(i)}.ts`,
          stars([i < 299 ? `c${String(i + 1)}` : 'v']),
        ]),
      ),
      'index.ts': stars(['c0']),
      'v.ts': VALUES,
    },
  }
  const USES =
    "import { Mixed, Base } from './index'\nexport class A extends Mixed {}\nexport class B extends Base {}\n"

  // In a process of its own, for a run that does not end cannot be stopped from inside. An answer takes
  // milliseconds, a second at the most, and none came in 25 seconds before. How many names and modules one
  // question asks is counted in `native/crates/eess-ts-native/src/rest/followed.rs`.
  it.each(Object.entries(RINGS))(
    '%s',
    (what, files) => {
      const config = write(join(dir, what), { ...files, 'a.ts': USES })
      expect(checked(new Project({ tsConfigFilePath: config }), 'a.ts', ['Root'])).toBe('Root:B')
      const asked = `
      import { classes, project } from ${JSON.stringify(INDEX)}
      const p = project(${JSON.stringify(config)})
      const of = (rule) => rule.should().notExist().violations().map((v) => v.element)
      const that = () => classes(p).that().resideInFile('**/a.ts').and()
      console.log(JSON.stringify([of(that().extend('Root')), of(that().implement('Root'))]))`
      const run = spawnSync(process.execPath, ['--input-type=module', '-e', asked], {
        encoding: 'utf8',
        timeout: 50_000,
      })
      expect(run.signal, 'the run was stopped').toBeNull()
      expect(JSON.parse(run.stdout), run.stderr).toEqual([['B'], []])
    },
    100_000,
  )
})

/** What `m.js` or `m.ts` writes after these, and which of `Root` and `Other` its `Base` extends. */
const HEAD =
  'class Root { r = 1 }\nclass Other { o = 1 }\nclass Base extends Root {}\nclass Second extends Other {}\nconst y = { Base }\nfunction g() { return { Base: Second } }\nconst { h } = { h: { Base: Second } }\n'
const OBJECTS: [string, string, string][] = [
  ['m.js', 'module.exports = { Base }', 'Root'],
  ['m.js', 'exports.Base = Base', 'Root'],
  ['m.js', 'module.exports = { ...y }', 'Root'],
  ['m.js', 'module.exports = { Base: Second, ...y }', 'Root'],
  ['m.js', 'module.exports = { ...y, ...g() }', 'Other'],
  ['m.js', 'module.exports = { ...y, ...h }', 'Other'],
  ['m.js', 'module.exports = { Base: Second }\nmodule.exports.Base = Base', 'Root'],
  // Nor is a constant of a JavaScript file, which may be what a `require()` gives
  ['m.js', 'const X = Second\nexport { X as Base }', 'Other'],
  ['m.ts', 'const o = { Base: Second, ...y }\nconst X = o.Base\nexport { X as Base }', 'Root'],
]
it.each(OBJECTS)('what is not followed, as before (bug 1197): %s, %s', (file, text, root) => {
  const config = write(join(dir, `object-${String(OBJECTS.findIndex(([, o]) => o === text))}`), {
    [file]: `${HEAD}${text}\n`,
    'a.ts': "import { Base } from './m'\nexport class A extends Base {}\n",
  })
  const p = project(config)
  const type = p._project.getSourceFileOrThrow('a.ts').getClassOrThrow('A').getType()
  expect(type.getProperty('r') ? 'Root' : type.getProperty('o') ? 'Other' : '').toBe(root)
  for (const name of ['Root', 'Other']) {
    const a = () => classes(p).that().resideInFile('**/a.ts')
    const selected = a().and().extend(name).should().notExist().violations()
    const without = a().should().extend(name).violations()
    expect(selected.map((v) => v.element)).toEqual([])
    expect(without.map((v) => v.element)).toEqual(['A'])
  }
})

// TypeScript reports error 2498 on the line, and hands on nothing of such a file.
it.each([
  ['v.d.ts', 'declare namespace N { const Base: number }\nexport = N\n'],
  ['v.js', 'const q = 1\nmodule.exports = { Base: q }\n'],
  ['v.js', 'module.exports = { Base: Math.max(1, 2) }\n'],
  ['v.js', 'module.exports = class { static Base = 1 }\n'],
])('an `export *` of %s, %s, leaves the name to the next', (file, text) => {
  const config = write(join(dir, `star-${String(text.length)}`), {
    ...module,
    [file]: text,
    'i.ts': "export * from './v'\nexport * from './n'\n",
    'a.ts': "import { Base } from './i'\nexport class A extends Base {}\n",
  })
  expect(checked(new Project({ tsConfigFilePath: config }), 'a.ts', ['Root'])).toBe('Root:A')
  expect(selected(project(config), 'a.ts', ['Root'])).toBe('Root:A')
})

it('a base is found however many classes, interfaces and aliases stand between', () => {
  const line = (kind: string, name: string) =>
    Array.from(
      { length: 90 },
      (_, i) =>
        `${kind} ${name}${String(i)} ${i === 0 ? '' : `extends ${name}${String(i - 1)} `}{}`,
    )
  const aliases = Array.from(
    { length: 90 },
    (_, i) => `type T${String(i)} = ${i === 0 ? 'I0' : `T${String(i - 1)}`}`,
  )
  const uses =
    'export class A extends C89 {}\nexport class B implements I89 {}\nexport class D extends A {}\nexport class E implements T89 {}'
  const text = [...line('class', 'C'), ...line('interface', 'I'), ...aliases, uses, ''].join('\n')
  const config = write(join(dir, 'long'), { 'a.ts': text })
  const that = () =>
    classes(project(config))
      .that()
      .haveNameMatching(/^[ABDE]$/)
  const of = (rule: ReturnType<typeof that>) =>
    rule
      .should()
      .notExist()
      .violations()
      .map((v) => v.element)
  expect(of(that().extend('C0'))).toEqual(['A', 'D'])
  expect(of(that().implement('I0'))).toEqual(['B', 'E'])
})

it('a base that is not found out is told, and the rule does not pass', () => {
  // Each constant is a member of the next, and the name that is asked grows by one at each.
  const line = Array.from({ length: 1001 }, (_, i) => `const c${String(i + 1)} = c${String(i)}.x`)
  const config = write(join(dir, 'told'), {
    'a.ts': `class c0 {}\n${line.join('\n')}\nexport class A extends c1001 {}\n`,
  })
  const rule = classes(project(config)).that().extend('Root').should().notExist()
  expect(() => rule.violations()).toThrow(
    /what `c1001` in \S+a\.ts names was not found out: 1001 names were asked.* The most of them in \S+a\.ts \(\d+\)\nFix: have these files import what they use from where it is declared/,
  )
})

/** Files `m0`, `m1` and on, each with a class of its own and up to four lines that hand on names of the others. */
function graph(random: (below: number) => number): Record<string, string> {
  const NAMES = ['A', 'B', 'C', 'default']
  const count = 2 + random(7)
  const other = () => `'./m${String(random(count))}'`
  const forms: ((name: string, own: string) => string)[] = [
    (name) => `export { ${NAMES[random(4)] ?? ''} as ${name} } from ${other()}`,
    (name) => `export * as ${name} from ${other()}`,
    (name) =>
      `import { ${NAMES[random(3)] ?? ''} as I${name} } from ${other()}\nexport { I${name} as ${name} }`,
    (name) => `import * as I${name} from ${other()}\nexport { I${name} as ${name} }`,
    (name) => `const V${name} = 1\nexport { V${name} as ${name} }`,
    (name, own) => `export { ${own} as ${name} }`,
  ]
  const text = (own: string) => {
    const left = [...NAMES]
    const lines = Array.from({ length: 1 + random(4) }, () => {
      const [name] = random(2) === 0 ? left.splice(random(left.length), 1) : []
      const form = forms[random(forms.length)]
      return name === undefined || form === undefined ? `export * from ${other()}` : form(name, own)
    })
    return [`class ${own} {}`, ...lines, ''].join('\n')
  }
  return Object.fromEntries(
    Array.from({ length: count }, (_, i) => [`m${String(i)}.ts`, text(`K${String(i)}`)]),
  )
}

it('files that hand on names of each other at random: the base is the one TypeScript finds', () => {
  let state = 1191
  const random = (below: number) => {
    state = (Math.imul(state, 1103515245) + 12345) & 0x7fffffff
    return (state >>> 8) % below
  }
  const at = join(dir, 'random')
  const read = ['A', 'B', 'C', 'default', 'A.B', 'B.A', 'C.C', 'A.B.C', 'B.B.A']
  const uses = read.map((name, i) => `export class U${String(i)} extends M.${name} {}\n`)
  const folders = Array.from({ length: 200 }, (_, i) => `g${String(i)}`)
  for (const folder of folders)
    write(join(at, folder), {
      ...graph(random),
      'a.ts': `import * as M from './m0'\n${uses.join('')}`,
    })
  const config = join(at, 'tsconfig.json')
  // Without `esModuleInterop`, with which TypeScript takes a module that holds itself for a circular alias.
  writeFileSync(
    config,
    JSON.stringify({
      compilerOptions: { ...OPTIONS, esModuleInterop: false },
      include: ['**/*.ts'],
    }),
  )
  const of = (file: string, element: string, base: string) =>
    `${relative(at, file)}: ${element} extends ${base}`
  const p = project(config)
  const found = Array.from({ length: 8 }, (_, i) => `K${String(i)}`).flatMap((base) =>
    classes(p)
      .that()
      .extend(base)
      .should()
      .notExist()
      .violations()
      .map((v) => of(v.file, v.element, base)),
  )
  const tsm = new Project({ tsConfigFilePath: config })
  const files = tsm.getSourceFiles()
  const wanted = files.flatMap((file) =>
    file.getClasses().flatMap((c) => {
      const base = c.getBaseClass()?.getName()
      return base === undefined ? [] : [of(file.getFilePath(), c.getName() ?? '', base)]
    }),
  )
  // Two stars that give one name differently: TypeScript follows the one while it compares them, and calls it a
  // circular alias. It finds no base there; the first star has it.
  const CIRCULAR = 2303
  const circular = new Set(
    files
      .filter((file) => file.getPreEmitDiagnostics().some((d) => d.getCode() === CIRCULAR))
      .map((file) => relative(at, file.getFilePath()).split('/')[0]),
  )
  const more = found.filter((one) => !wanted.includes(one) && !circular.has(one.split('/')[0]))
  expect({ missed: wanted.filter((one) => !found.includes(one)), more }).toEqual({
    missed: [],
    more: [],
  })
  expect(wanted.length).toBeGreaterThan(50)
}, 100_000)

it('a property typed by a name that is a type and a value has the type', () => {
  const config = write(join(dir, 'any'), {
    'a.ts':
      'class Other {}\ntype X = any\nconst X = Other\nexport class A {\n  a: X = 1\n}\nexport class B {\n  b: Other = new X()\n}\n',
  })
  const rule = classes(project(config)).should().satisfy(noAnyProperties())
  expect(rule.violations().map((v) => v.element)).toEqual(['a'])
})

/** `EESS_TYPES_ROOT` names a `node_modules` that holds React's types: run by hand, as `the-types-every-project-has`. */
const TYPES = process.env['EESS_TYPES_ROOT'] ?? ''
it.runIf(existsSync(join(TYPES, '@types/react')))('the types of React themselves', () => {
  const at = join(dir, 'react')
  const uses = [
    "import { PureComponent } from 'react'\nexport class A extends PureComponent {}",
    "import React from 'react'\nexport class A extends React.PureComponent {}",
    "import * as React from 'react'\nexport class A extends React.PureComponent {}\nexport class B implements React.ComponentLifecycle<1, 2> {}",
    "import { Component as Base, type FC } from 'react'\nexport class A extends Base {}\nexport class B implements FC {}",
  ]
  const config = write(
    at,
    Object.fromEntries(uses.map((text, i) => [`${String(i)}.ts`, `${text}\n`])),
  )
  cpSync(realpathSync(join(TYPES, '@types/react')), join(at, 'node_modules/@types/react'), {
    recursive: true,
  })
  const names = ['Component', 'PureComponent', 'Base', 'NewLifecycle', 'FunctionComponent', 'FC']
  const tsm = new Project({ tsConfigFilePath: config })
  const answers = uses.map((_, i) => selected(project(config), `${String(i)}.ts`, names))
  expect(answers).toEqual([
    'Component:A PureComponent:A',
    'Component:A PureComponent:A',
    'Component:A PureComponent:A NewLifecycle:B',
    'Component:A Base:A FunctionComponent:B FC:B',
  ])
  expect(uses.map((_, i) => checked(tsm, `${String(i)}.ts`, names))).toEqual(answers)
})
