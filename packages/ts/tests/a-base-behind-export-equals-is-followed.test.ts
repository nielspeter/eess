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
import { dirname, join, resolve } from 'node:path'
import { spawnSync } from 'node:child_process'
import { pathToFileURL } from 'node:url'
import { Node, Project, type ClassDeclaration, type ExpressionWithTypeArguments } from 'ts-morph'
import { classes, project } from '../src/index.js'
import { noAnyProperties } from '../src/rules/typescript.js'
import type { ArchProject } from '../src/index.js'

/**
 * Bug 1191: `extend()` and `implement()` followed a base through `export` declarations alone. Behind an
 * `export =`, as the types of React have it, behind `module.exports`, in a namespace, or by a name that is
 * another name, the walk of ADR-017 ended in silence: `extend('Component')` was green over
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
const object = { 'n.js': `${DECLARED}module.exports = { Base }\n` }
const one = { 'n.js': `${DECLARED}module.exports = Base\n` }
const equals = { 'n.ts': `${DECLARED}export = Base\n` }
const space = { 'n.ts': NAMESPACE }
/** `X` and `P`, each a type and a value. */
const TYPE_AND_VALUE =
  'class Root {}\nclass Other extends Root {}\ninterface Top {}\ninterface Props extends Top {}\ninterface X extends Props {}\nconst X = Other\ntype P = Props\nconst P = Other\n'
const module = { 'n.ts': 'export class Root {}\nexport class Base extends Root {}\n' }

/** A file that names a base, the files that it is in, and each name that selects a class of it. */
const FORMS: [string, Record<string, string>, string, string][] = [
  // `module.exports = { Base }`
  ['a.ts', object, "import { Base as X } from './n'\nclass A extends X {}", 'Root:A Base:A X:A'],
  ['a.ts', object, "import n from './n'\nclass A extends n.Base {}", 'Root:A Base:A'],
  ['a.ts', object, "import * as n from './n'\nclass A extends n.Base {}", 'Root:A Base:A'],
  ['a.ts', object, "import n = require('./n')\nclass A extends n.Base {}", 'Root:A Base:A'],
  ['a.js', object, "const { Base: X } = require('./n')\nclass A extends X {}", 'Root:A Base:A X:A'],
  ['a.js', object, "const X = require('./n').Base\nclass A extends X {}", 'Root:A Base:A X:A'],
  // `tsc` writes this.
  ['a.js', object, "const n_1 = require('./n')\nclass A extends n_1.Base {}", 'Root:A Base:A'],
  [
    'a.ts',
    { 'n.js': `${DECLARED}module.exports = { X: Base }\n` },
    "import { X } from './n'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    { ...object, 'm.js': "module.exports = { ...require('./n') }\n" },
    "import { Base as X } from './m'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    { ...object, 'm.js': "exports.X = require('./n').Base\n" },
    "import { X } from './m'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    {
      'n.js': `Object.defineProperty(exports, '__esModule', { value: true })\n${DECLARED}exports.default = Base\n`,
    },
    "import { default as X } from './n'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  // With no `__esModule`, the default import is the whole module.
  [
    'a.ts',
    { 'n.js': `${DECLARED}exports.default = Base\n` },
    "import n, { default as X } from './n'\nclass A extends X {}\nclass B extends n.default {}",
    'Root:B Base:B X:A',
  ],
  // `module.exports = Base`
  ['a.ts', one, "import X from './n'\nclass A extends X {}", 'Root:A Base:A X:A'],
  ['a.ts', one, "import X = require('./n')\nclass A extends X {}", 'Root:A Base:A X:A'],
  ['a.js', one, "const X = require('./n')\nclass A extends X {}", 'Root:A Base:A X:A'],
  [
    'a.ts',
    { ...one, 'm.js': "module.exports = require('./n')\n" },
    "import X from './m'\nclass A extends X {}",
    'Root:A Base:A X:A',
  ],
  [
    'a.ts',
    { 'n.js': `${DECLARED}class Other extends Base {}\nmodule.exports = Base\nBase.X = Other\n` },
    "import X from './n'\nclass A extends X.X {}",
    'Root:A Base:A Other:A',
  ],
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
    "import * as n from './n'\nconst o = { X: n.Base }\nclass A extends o.X {}",
    'Root:A Base:A',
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
    {
      'n.ts': `${TYPE_AND_VALUE}namespace N { export interface Base extends Top {} }\nconst N = { Base: Other }\nexport = N\n`,
    },
    "import { Base as Y } from './n'\nclass A implements Y {}\nclass B extends Y {}",
    'Root:B Base:A Other:B Top:A',
  ],
  [
    'a.ts',
    {},
    `${TYPE_AND_VALUE}namespace N { export const Base = Other }\nnamespace N { export interface Base extends Top {} }\nclass A implements N.Base {}\nclass B extends N.Base {}`,
    'Root:B,Other Base:A Other:B Top:A',
  ],
  [
    'a.ts',
    {},
    `${TYPE_AND_VALUE}namespace N { export interface Base extends Top {} }\nconst M = { Base: Other }\nconst N = M\nclass A implements N.Base {}\nclass B extends N.Base {}`,
    'Root:B,Other Base:A Other:B Top:A',
  ],
  // What a `require()` gives is an alias, and stands for a type too
  [
    'a.ts',
    { ...object, 'm.js': "const { Base: X } = require('./n')\nmodule.exports = { X }\n" },
    "import { X } from './m'\nclass A extends X {}\nclass B implements X {}",
    'Root:A Base:A,B X:A,B',
  ],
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
  const ring = (count: number, text: (i: number, others: string[]) => string, js = false) => {
    const all = Array.from({ length: count }, (_, i) => `s${String(i)}`)
    return Object.fromEntries(
      all.map((own, i) => [
        `${own}.${js ? 'js' : 'ts'}`,
        text(
          i,
          all.filter((o) => o !== own),
        ),
      ]),
    )
  }
  const stars = (of: string[]) => of.map((o) => `export * from './${o}'\n`).join('')
  const spread = (of: string[]) => `module.exports = { ${of.map((o) => `...${o}`).join(', ')} }\n`
  const required = (of: string[]) => of.map((o) => `require('./${o}')`)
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
    'CommonJS files that spread each other': {
      ...ring(8, (_, others) => spread(required(others)), true),
      'index.js': spread(required(['v', 's0'])),
      'v.ts': VALUES,
    },
    'CommonJS files that spread a member of each other': {
      ...ring(
        2,
        (_, others) => {
          const [other = '', v = ''] = required([...others, 'v'])
          return spread([`${other}.x`, `${other}.y`, v])
        },
        true,
      ),
      'index.ts': "export * from './s0'\n",
      'v.ts': VALUES,
    },
    'CommonJS files that are the default of each other': {
      ...ring(
        2,
        (_, [other = '']) =>
          `module.exports = require('./${other}').default\nexports.Base = require('./v').Base\n`,
        true,
      ),
      'index.ts': "export * from './s0'\n",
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
      // TypeScript itself gives up on objects that spread each other: each is `any`.
      const said = what.includes('spread') ? '' : 'Root:B'
      expect(checked(new Project({ tsConfigFilePath: config }), 'a.ts', ['Root'])).toBe(said)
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
