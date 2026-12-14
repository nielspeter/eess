import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0725, ADR-025 clause 6: a type read is answered by "a `Program` built from the rule's
 * tsconfig, with the `typescript` package that project resolves", and by eess-ts's own `typescript`
 * where the project resolves none. These drive the BUILT command line over a rule whose condition
 * reads a type, with `EESS_VIEW_CHECKER_LOG` set, which writes each checker's TypeScript to stderr.
 * The project's own `typescript` is a package of another version: it is eess-ts's TypeScript under
 * a version of its own, so the version the checker reports says which package it read.
 */

const PKG = path.resolve(import.meta.dirname, '../..')
const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const OWN = createRequire(path.join(PKG, 'package.json')).resolve('typescript')
const ownManifest: unknown = createRequire(path.join(PKG, 'package.json'))(
  'typescript/package.json',
)
const OWN_VERSION =
  typeof ownManifest === 'object' && ownManifest !== null && 'version' in ownManifest
    ? String(ownManifest.version)
    : '(no version)'
const FIXTURE_VERSION = '5.9.3-eess-0725'
const tmpDirs: string[] = []

const RULES = `import { project, classes, defineCondition, createViolation } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

const typed = defineCondition('reads a type', (cs, ctx) =>
  cs.map((c) => createViolation(c, c.getName() + ' ' + c.getProperties().map((x) => x.getType().getText()).join(','), ctx)),
)

export default [classes(p).should().satisfy(typed).rule({ id: 'demo/typed' })]
`

function project(ownTypescript: boolean): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-checker-ts-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(path.join(dir, 'src', 'a.ts'), 'export class A {\n  x = 1\n}\n')
  fs.writeFileSync(path.join(dir, 'arch.rules.ts'), RULES)
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(PKG, path.join(scope, 'eess-ts'))
  if (ownTypescript) {
    const ts = path.join(dir, 'node_modules', 'typescript')
    fs.mkdirSync(ts)
    fs.writeFileSync(
      path.join(ts, 'package.json'),
      JSON.stringify({ name: 'typescript', version: FIXTURE_VERSION, main: 'index.cjs' }),
    )
    fs.writeFileSync(
      path.join(ts, 'index.cjs'),
      `module.exports = { ...require(${JSON.stringify(OWN)}), version: ${JSON.stringify(FIXTURE_VERSION)} }\n`,
    )
  }
  return dir
}

/** The checkers the run built, as `EESS_VIEW_CHECKER_LOG` reports them. */
function checkers(dir: string): string[] {
  const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.ts', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, EESS_VIEW_CHECKER_LOG: '1', NO_COLOR: '1' },
  })
  expect(r.stdout).toContain('A number')
  return r.stderr.split('\n').filter((l) => l.startsWith('[eess-view] TypeScript'))
}

afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe("the checker reads with the project's own TypeScript (bug 0725)", () => {
  it("a type read is answered by the typescript package the rule's project resolves", () => {
    const dir = project(true)
    const lines = checkers(dir)
    expect(lines).toHaveLength(1)
    expect(lines[0]).toContain(`TypeScript ${FIXTURE_VERSION} (the project's,`)
    expect(lines[0]).toContain(path.join(dir, 'node_modules', 'typescript'))
  })

  it('a project that resolves no typescript is answered by eess-ts its own', () => {
    const dir = project(false)
    const lines = checkers(dir)
    expect(lines).toHaveLength(1)
    expect(lines[0]).toContain(`TypeScript ${OWN_VERSION} (eess-ts's own,`)
  })
})
