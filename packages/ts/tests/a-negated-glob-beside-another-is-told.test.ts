import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { ArchRuleError, modules, onlyImportFrom, project } from '../src/index.js'
import { onlyDependOn } from '../src/rules/dependencies.js'
import { layeredArchitecture, strictBoundaries } from '../src/presets/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1260: an import is allowed where any one glob of `onlyImportFrom()` allows it, so a `!` beside another
 * takes nothing out: `onlyImportFrom('src/**', '!src/infra/**')` was green over every import from `src/infra`.
 */
const FILES: Record<string, string> = {
  'src/app/order.ts':
    "import { db } from '../infra/db.js'\nimport type { Row } from '../infra/row.js'\nimport { k } from 'kit'\nexport const order = [db, k]\nexport type { Row }\n",
  'src/app/menu.ts': "import { open } from '../infra/index.js'\nexport const menu = open\n",
  'src/infra/db.ts': 'export const db = 1\n',
  'src/infra/row.ts': 'export type Row = string\n',
  'src/infra/index.ts': 'export const open = 1\n',
  'node_modules/kit/package.json': '{ "name": "kit", "types": "index.d.ts" }',
  'node_modules/kit/index.d.ts': 'export declare const k: number\n',
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
}

const write = (root: string, files: Record<string, string>) => {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, name)), { recursive: true })
    writeFileSync(join(root, name), text)
  }
  return project(join(root, 'tsconfig.json'))
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1260-'))
  p = write(join(dir, 'plain'), FILES)
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

type Rule = { violations(): ArchViolation[] }
const app = () => modules(p).that().resideInFolder('src/app/**').should()
/** What a rule finds, each by the import that it names, or by what the finding of the rule itself says to do. */
const found = (rule: Rule) =>
  rule.violations().map((v) => {
    if (v.bypassFilters !== true) return / "([^"]+)" /.exec(v.message)?.[1]
    expect(v.message).toContain("A glob of this rule's import condition takes nothing out")
    // For a host that shows the message alone.
    expect(v.message).toContain(v.suggestion)
    return v.suggestion
  })
const TWO_STEPS =
  'Write two steps: .onlyImportFrom("src/**", "kit").andShould().notImportFrom("src/infra/**").'
const INFRA = ['src/infra/index.ts', 'src/infra/db.ts', 'src/infra/row.ts'].map((file): unknown =>
  expect.stringContaining(file),
)

describe('a `!` beside another glob of onlyImportFrom() is told', () => {
  it('and the two steps it says to write find the imports that passed', () => {
    const rule = app().onlyImportFrom('src/**', 'kit', '!src/infra/**')
    expect(rule.violations().map((v) => v.message)).toEqual([
      expect.stringContaining(
        'A glob of this rule\'s import condition takes nothing out: an import is allowed where any one of the step\'s globs allows it. Beside another glob, "!src/infra/**" keeps out no import that the other allows, and allows each that it does not name. Write two steps:',
      ),
    ])
    expect(found(rule)).toEqual([TWO_STEPS])
    const steps = app().onlyImportFrom('src/**', 'kit').andShould().notImportFrom('src/infra/**')
    expect(found(steps)).toEqual(INFRA)
  })

  it('whatever the order, and however the step is written', () => {
    for (const rule of [
      app().onlyImportFrom('!src/infra/**', 'src/**', 'kit'),
      // A folder's own path is no name of an import (bug 1207), so what is to be written has its stars.
      app().onlyImportFrom('src/**', 'kit', '!src/infra'),
      app().satisfy(onlyImportFrom('src/**', 'kit', '!src/infra/**')),
      app().satisfy(onlyDependOn('src/**', 'kit', '!src/infra/**')),
      app().notImportFrom('zed').andShould().onlyImportFrom('src/**', 'kit', '!src/infra/**'),
    ]) {
      expect(found(rule)).toEqual([TWO_STEPS])
    }
  })

  it('beside a glob that has no part in it, for all else is allowed too', () => {
    // `src/app` and `kit` were let through, and the rule allows `src/shared` alone.
    expect(found(app().onlyImportFrom('src/shared/**', '!src/infra/**'))).toEqual([
      'Write two steps: .onlyImportFrom("src/shared/**").andShould().notImportFrom("src/infra/**").',
    ])
  })

  it('two of them, each of which allows what the other names', () => {
    const rule = app().onlyImportFrom('!src/infra/**', '!kit')
    expect(found(rule)).toEqual([
      'Write .notImportFrom("src/infra/**", "kit") in the place of the step.',
    ])
    const instead = found(app().notImportFrom('src/infra/**', 'kit'))
    expect(instead).toHaveLength(4)
    expect(instead).toEqual(expect.arrayContaining([...INFRA, 'kit']))
  })

  it('with the options of the step', () => {
    const options = { ignoreTypeImports: true }
    const rule = app().onlyImportFromWithOptions(['src/**', 'kit', '!src/infra/**'], options)
    expect(found(rule)).toEqual([
      'Write two steps: .onlyImportFromWithOptions(["src/**", "kit"], { ignoreTypeImports: true }).andShould().notImportFromWithOptions(["src/infra/**"], { ignoreTypeImports: true }).',
    ])
    const steps = app()
      .onlyImportFromWithOptions(['src/**', 'kit'], options)
      .andShould()
      .notImportFromWithOptions(['src/infra/**'], options)
    expect(found(steps)).toEqual(INFRA.slice(0, 2))
  })

  it('of a preset, whose options hold the glob', () => {
    const rules = layeredArchitecture(p, {
      layers: { infra: 'src/infra/**', app: 'src/app/**' },
      shared: ['src/**', 'kit', '!src/infra/**'],
      strict: true,
      report: 'builders',
    })
    expect(rules.flatMap(found)).toContain(
      'Take each glob with a "!" out of the preset\'s options, and write a rule beside it of the same modules, with .notImportFrom("src/infra/**").',
    )
  })
})

describe('nothing is said of a `!` that does what it reads as', () => {
  it('alone, or written twice', () => {
    for (const globs of [['!src/infra/**'], ['!src/infra/**', '!src/infra/**']]) {
      expect(found(app().onlyImportFrom(...globs))).toEqual(INFRA)
    }
  })

  it('beside an exception to it: a part of what it names', () => {
    const but = (...globs: string[]) => found(app().onlyImportFrom('!src/infra/**', ...globs))
    expect(but('src/infra/index.ts')).toEqual(INFRA.slice(1))
    expect(but('src/infra/index.ts', 'src/infra/r*.ts')).toEqual(INFRA.slice(1, 2))
    // The whole of it is no exception.
    expect(but('src/infra/**/*')).toEqual([expect.stringMatching(/^Write two steps: /)])
  })

  it('in a preset whose own folders are such an exception', () => {
    // What lies outside `src` is shared: `app` may import `tools`, and not `infra`.
    const files = {
      ...FILES,
      'src/app/log.ts': "import { log } from '../../tools/log.js'\nexport const said = log\n",
      'tools/log.ts': 'export const log = 1\n',
      'tsconfig.json': FILES['tsconfig.json']?.replace('["src"]', '["src", "tools"]') ?? '',
    }
    const rules = strictBoundaries(write(join(dir, 'outside'), files), {
      folders: 'src/*',
      shared: ['!src/**'],
      report: 'builders',
    })
    const crossing = rules.flatMap((rule) => rule.violations())
    expect(crossing.map((v) => [v.ruleId, v.message])).toEqual(
      INFRA.map((file): unknown => ['preset/boundaries/no-cross-boundary', file]),
    )
  })
})

describe('at the doors that end a rule', () => {
  it('check() and warn() throw', () => {
    const rule = () => app().onlyImportFrom('src/**', '!src/infra/**')
    expect(() => rule().check()).toThrow(ArchRuleError)
    expect(() => rule().warn()).toThrow(ArchRuleError)
  })

  it('eess-ts check is red, whatever waives the rule', () => {
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    writeFileSync(
      join(dir, 'plain', 'arch.rules.mjs'),
      `import { modules, project } from '${index}'\nexport default [modules(project('tsconfig.json')).should().onlyImportFrom('src/**', 'kit', '!src/infra/**').excluding(/.*/).rule({ id: 'app/no-infra' })]\n`,
    )
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs'], {
      cwd: join(dir, 'plain'),
      encoding: 'utf8',
    })
    expect(`${run.stdout}${run.stderr}`).toContain(TWO_STEPS)
    expect(run.status).toBe(1)
  })
})
