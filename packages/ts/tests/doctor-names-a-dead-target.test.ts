/**
 * `doctor` and `diagnose()` name each glob that a rule forbids an import by and that nothing meets, and say what keeps the others
 * alive; `explain` shows what a rule declares missing (plan 1248).
 */
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { diagnose, modules, project } from '../src/index.js'
import type { ArchProject } from '../src/index.js'

const FILES = {
  'package.json': '{ "name": "targets", "private": true, "type": "module" }\n',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "strict": true, "types": [] }, "include": ["src"] }\n',
  'src/app/a.ts': "import { b } from '../infra/b.js'\nexport const a = b\n",
  'src/infra/b.ts': 'export const b = 1\n',
  'src/v2/c.ts': 'export const c = 1\n',
  // No file of the project's: what a build left behind.
  'src/old/cache/x.json': '{}\n',
  'apps/x.json': '{}\n',
}

const RULES = {
  'dead.rules.mjs': `
export default [
  modules(p).should().notImportFrom('src/infar/**', 'src/infra/**', 'src/old/**', 'knex').rule({ id: 't/dead' }),
  modules(p).should().onlyHaveTypeImportsFrom('src/gone/**').rule({ id: 't/types' }),
]
`,
  'right.rules.mjs': `
export default [
  modules(p).should().notImportFrom('src/infra/**', 'src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' }).rule({ id: 't/right', because: 'v1 is gone' }),
  modules(p).should().notImportFrom('src/infra/**').rule({ id: 't/plain' }),
]
`,
}

let dir: string
let p: ArchProject

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-1248-targets-')))
  const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
  const head = `import { modules, project } from '${index}'\nconst p = project('tsconfig.json')\n`
  const rules = Object.entries(RULES).map(([name, text]) => [name, head + text] as const)
  for (const [name, text] of [...Object.entries(FILES), ...rules]) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  // The repository, so that the walk of the disk ends here.
  mkdirSync(join(dir, '.git'))
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

/** What the command says over a rule file, and how it ends. */
function run(...args: string[]): { said: string; out: string; status: number | null } {
  const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
  const ran = spawnSync(process.execPath, [cli, ...args], { cwd: dir, encoding: 'utf8' })
  return { said: `${ran.stdout}${ran.stderr}`, out: ran.stdout, status: ran.status }
}
/** The document that the command writes. */
const documentOf = (...args: string[]): unknown => JSON.parse(run(...args).out)

const INFAR = `nothing meets "src/infar/**", so the rule forbids nothing by it: no file that the project reads, no import of it, no installed package, and no file on disk under <dir>. "src/infra" is there (src/infra): if it is meant, write "src/infra/**". If it is right that nothing is there, not yet or no longer, declare it: .expectMissing('src/infar/**', { not: 'src/infra' }).`

describe('a glob that a rule forbids an import by, and that nothing meets', () => {
  it('is told by `doctor`, which says what keeps the others alive', () => {
    const { said, status } = run('doctor', 'dead.rules.mjs', '--format', 'terminal')
    expect(status).toBe(1)
    expect(said.replaceAll(dir, '<dir>')).toContain(INFAR)
    expect(said).toContain(".expectMissing('src/gone/**').")
    expect(said).toContain(
      'Globs that the rules forbid an import by: 5 (1 met by a file that the project reads, 1 met by the disk alone, 1 not asked, 2 met by nothing).',
    )
    expect(said).toContain('src/old/** (t/dead): src/old/cache/x.json')
  })

  it('is told in the document of doctor, with the ground of each', () => {
    expect(documentOf('doctor', 'dead.rules.mjs', '--format', 'json')).toMatchObject({
      findings: [
        { kind: 'dead-glob', rule: 't/dead', glob: 'src/infar/**', onDisk: 'absent' },
        { kind: 'dead-glob', rule: 't/types', glob: 'src/gone/**', onDisk: 'absent' },
      ],
      targets: [
        { rule: 't/dead', glob: 'src/infar/**', ground: 'none' },
        { rule: 't/dead', glob: 'src/infra/**', ground: 'project', at: 'src/infra/b.ts' },
        { rule: 't/dead', glob: 'src/old/**', ground: 'disk', at: 'src/old/cache/x.json' },
        { rule: 't/dead', glob: 'knex', ground: 'not-asked' },
        { rule: 't/types', glob: 'src/gone/**', ground: 'none' },
      ],
    })
  })

  it('is told by `diagnose()`, and not where it is declared', () => {
    const told = (...globs: string[]) =>
      modules(p)
        .should()
        .notImportFrom(...globs)
    const [found, ...more] = diagnose([told('src/infar/**', 'src/infra/**')])
    expect(more).toEqual([])
    expect(found).toMatchObject({ kind: 'dead-glob', position: 'condition', fault: 'no-match' })
    expect(found?.advice.replaceAll(dir, '<dir>')).toBe(INFAR)
    expect(diagnose([told('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' })])).toEqual([])
    // What `check` says of it is as it was.
    expect(told('src/infar/**').violations()).toHaveLength(0)
  })

  // Written from the project's folder, from `src`, and from there with a name beside it that is one slip away.
  it.each([
    ['src/gone/**', undefined, undefined],
    ['src/infar/**', 'src/infra/**', 'src/infra'],
    ['infra/**', 'src/infra/**', 'src/infra/**'],
    ['app/**', 'src/app/**', ['src/app/**', 'apps']],
  ])(
    'is told with a glob that reaches something, and a declaration that stands: %s',
    (glob, write, not) => {
      const forbids = (text: string) => modules(p).should().notImportFrom(text)
      const [found] = diagnose([forbids(glob)])
      const quoted = (names: string | string[]) =>
        Array.isArray(names) ? `[${names.map((name) => `'${name}'`).join(', ')}]` : `'${names}'`
      const option = not === undefined ? '' : `, { not: ${quoted(not)} }`
      expect(found?.advice).toContain(`declare it: .expectMissing('${glob}'${option}).`)
      const declared =
        not === undefined
          ? forbids(glob).expectMissing(glob)
          : forbids(glob).expectMissing(glob, { not })
      expect(declared.violations()).toHaveLength(0)
      expect(diagnose([declared])).toEqual([])
      if (write === undefined) return
      expect(found?.advice).toContain(`"${write}"`)
      expect(diagnose([forbids(write)])).toEqual([])
    },
  )

  it('is no finding of `doctor` where it is declared, and the ground says so', () => {
    const { said, status } = run('doctor', 'right.rules.mjs', '--format', 'terminal')
    expect([status, said]).toEqual([0, expect.stringContaining('1 declared missing')])
    expect(documentOf('doctor', 'right.rules.mjs', '--format', 'json')).toMatchObject({
      findings: [],
      targets: [{ ground: 'project' }, { glob: 'src/v1/**', ground: 'declared' }, {}],
    })
  })
})

describe('`explain` shows what a rule declares missing', () => {
  it('in JSON, for the rule that declares and for no other', () => {
    const document = documentOf('explain', 'right.rules.mjs')
    expect(document).toMatchObject({
      rules: [{ id: 't/right', declaredMissing: ['src/v1/**'] }, { id: 't/plain' }],
    })
    expect(document).not.toHaveProperty('rules.1.declaredMissing')
  })

  it('in the table and in the block for an agent', () => {
    const table = run('explain', 'right.rules.mjs', '--markdown').out
    expect(table).toMatch(/t\/right \|.*\(declared missing: `src\/v1\/\*\*`\)/)
    expect(table).not.toMatch(/t\/plain \|.*declared missing/)
    const agent = run('explain', 'right.rules.mjs', '--format', 'agent').out
    expect(agent).toContain('(declared missing: `src/v1/**`)')
  })
})
