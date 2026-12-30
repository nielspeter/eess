import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { Project } from 'ts-morph'
import { dependOn, modules, onlyHaveTypeImportsFrom, project } from '../src/index.js'
import type { ArchProject } from '../src/index.js'

/**
 * Bug 1189: an import that leads to no source file (a stylesheet, an image, a file that is gone, a script)
 * was known by its text alone, `./a.css`, which no glob that names a folder or starts with a star matches:
 * `notImportFrom('**\/*.css')` found nothing, and said nothing. It has a path as every import has.
 */
/** Each import of `src/ui/<name>.ts`, with the path it leads to. */
const IMPORTS = {
  css: ['./a.css', 'src/ui/a.css'],
  above: ['../a.css', 'src/a.css'],
  below: ['./deep/a.css', 'src/ui/deep/a.css'],
  vue: ['./App.vue', 'src/ui/App.vue'],
  // No file of that name is there.
  gone: ['./missing.js', 'src/ui/missing.js'],
  // What a bundler reads of a name ends at its query or its fragment.
  raw: ['./a.css?raw', 'src/ui/a.css'],
  icon: ['./icons.svg#home', 'src/ui/icons.svg'],
  // And a `#` in a folder's name is a letter of it.
  sharp: ['../C#/a.css', 'src/C#/a.css'],
  // A JavaScript file, which this project does not take in.
  js: ['./old.js', 'src/ui/old.js'],
  // A file of the project that exports nothing, imported for what it does: TypeScript calls it no module.
  script: ['./setup.js', 'src/ui/setup.ts'],
  alias: ['@/setup.js', 'src/setup.ts'],
} as const
type Name = keyof typeof IMPORTS
const isName = (name: string): name is Name => name in IMPORTS
const NAMES = Object.keys(IMPORTS).filter(isName)
const FILES: Record<string, string> = {
  ...Object.fromEntries(
    NAMES.map((name) => [`src/ui/${name}.ts`, `import '${IMPORTS[name][0]}'\nexport {}\n`]),
  ),
  'src/ui/setup.ts': 'console.log(1)',
  'src/setup.ts': 'console.log(1)',
  ...Object.fromEntries(
    ['ui/a.css', 'a.css', 'ui/deep/a.css', 'ui/App.vue', 'ui/icons.svg', 'C#/a.css'].map((n) => [
      `src/${n}`,
      '',
    ]),
  ),
  'src/ui/old.js': 'module.exports = 1',
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1189-'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const onDisk = (moduleResolution: string, module: string): ArchProject => {
  const at = join(dir, moduleResolution)
  const compilerOptions = {
    module,
    moduleResolution,
    noEmit: true,
    types: [],
    baseUrl: '.',
    paths: { '@/*': ['./src/*'] },
  }
  const files = {
    ...FILES,
    'package.json': '{ "type": "module" }',
    'tsconfig.json': JSON.stringify({ compilerOptions, include: ['src'] }),
  }
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(at, name)), { recursive: true })
    writeFileSync(join(at, name), text)
  }
  return project(join(at, 'tsconfig.json'))
}

/** The modules, by name, that a rule's findings stand in, and what they say. */
const found = (rule: { violations(): { file: string; message: string }[] }) =>
  rule.violations().map((v) => ({ name: basename(v.file, '.ts'), message: v.message }))
const names = (rule: Parameters<typeof found>[0]) =>
  found(rule)
    .map((v) => v.name)
    .sort()
const those = (holds: (path: string, text: string) => boolean): string[] =>
  NAMES.filter((name) => holds(IMPORTS[name][1], IMPORTS[name][0])).sort()

describe.each([
  ['bundler', 'esnext'],
  ['node16', 'node16'],
  ['node10', 'esnext'],
  ['classic', 'esnext'],
])('under moduleResolution %s', (moduleResolution, module) => {
  let p: ArchProject
  beforeAll(() => {
    p = onDisk(moduleResolution, module)
  })

  it.each([
    ['**/*.css', (path: string) => path.endsWith('.css')],
    ['**/a.css', (path: string) => path.endsWith('/a.css')],
    ['src/ui/**', (path: string) => path.startsWith('src/ui/')],
    ['**/ui/*', (path: string) => /^src\/ui\/[^/]+$/.test(path)],
    ['src/a.css', (path: string) => path === 'src/a.css'],
    ['**/setup.ts', (path: string) => path.endsWith('/setup.ts')],
    ['**/{missing,old}.js', (path: string) => /(missing|old)\.js$/.test(path)],
    ['**/C#/**', (path: string) => path.includes('/C#/')],
    ['**', () => true],
    ['!**/ui/**', (path: string) => !path.includes('/ui/')],
    ['**/lib/**', () => false],
    // By its text, as before.
    ['./a.css', (_: string, text: string) => text === './a.css'],
    ['../a.css', (_: string, text: string) => text === '../a.css'],
    ['./a.css?raw', (_: string, text: string) => text === './a.css?raw'],
    ['@/setup.js', (_: string, text: string) => text === '@/setup.js'],
  ])('%s finds every import that leads there', (glob, holds) => {
    expect(names(modules(p).should().notImportFrom(glob))).toEqual(those(holds))
    // One question in every rule that asks it.
    expect(names(modules(p).that().importFrom(glob).should().notExist())).toEqual(those(holds))
    const missed = those((path, text) => !holds(path, text))
    expect(names(modules(p).should().onlyImportFrom(glob))).toEqual(missed)
    const importers = modules(p).that().resideInFile('src/ui/!(setup).ts')
    expect(names(importers.should().satisfy(dependOn(glob)))).toEqual(missed)
  })
})

it('a finding names the path where a glob found that, and the text where it found the text', () => {
  const p = onDisk('bundler', 'esnext')
  const css = modules(p).that().resideInFile('**/css.ts')
  const at = join(dir, 'bundler', 'src/ui/a.css')
  expect(found(css.should().notImportFrom('**/*.css'))).toEqual([
    { name: 'css', message: `css.ts imports "${at}" which matches forbidden [**/*.css]` },
  ])
  expect(found(css.should().notImportFrom('./a.css'))).toEqual([
    { name: 'css', message: 'css.ts imports "./a.css" which matches forbidden [./a.css]' },
  ])
  // Known to a baseline by the text, as it was.
  expect(found(css.should().onlyImportFrom('**/lib/**'))).toEqual([
    {
      name: 'css',
      message: 'css.ts imports "./a.css" which does not match any of [**/lib/**]',
    },
  ])
})

it('a project held in memory names them so too', () => {
  const tsm = new Project({ useInMemoryFileSystem: true })
  tsm.createSourceFile('/src/ui/a.ts', "import './a.css'\nimport './setup'\n")
  tsm.createSourceFile('/src/ui/setup.ts', 'console.log(1)')
  const p: ArchProject = {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
  const messages = (glob: string) =>
    found(modules(p).should().notImportFrom(glob)).map((v) => v.message)
  expect(messages('src/ui/**')).toEqual([
    'a.ts imports "src/ui/a.css" which matches forbidden [src/ui/**]',
    'a.ts imports "src/ui/setup.ts" which matches forbidden [src/ui/**]',
  ])
})

it('an import() of one, a re-export of one and a type of one are found so', () => {
  const tsm = new Project({ useInMemoryFileSystem: true })
  tsm.createSourceFile('/src/called.ts', "export const later = () => import('./a.css')")
  tsm.createSourceFile('/src/given.ts', "export * from './a.css'")
  tsm.createSourceFile('/src/typed.ts', "import type { A } from './a.css'\nexport type B = A")
  tsm.createSourceFile('/src/value.ts', "import { a } from './a.css'\nexport const b = a")
  const p: ArchProject = {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
  expect(names(modules(p).should().notImportFrom('**/*.css'))).toEqual([
    'called',
    'given',
    'typed',
    'value',
  ])
  const erased = modules(p).should().notImportFromWithOptions(['**/*.css'], {
    ignoreTypeImports: true,
  })
  expect(names(erased)).toEqual(['called', 'given', 'value'])
  const typesOnly = modules(p).should().satisfy(onlyHaveTypeImportsFrom('**/*.css'))
  expect(names(typesOnly)).toEqual(['given', 'value'])
})
