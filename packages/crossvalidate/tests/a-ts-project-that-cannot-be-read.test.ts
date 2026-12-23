// Bug 0910: a source file the tsconfig takes in and eess could not read was a file with no class, so a
// binding over the project missed what is in it and said nothing. The project is refused, by the file.
// A file `files` names and the disk does not hold is such a file for any user, on any system.
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { isArchConfigError, project } from '@nielspeter/eess-ts'
import { diagram } from '@nielspeter/eess-mermaid'
import { corpusFromText } from '@nielspeter/eess-md'
import { adrCitationsResolve } from '../src/md-ts.js'
import { diagramMatchesCode } from '../src/mermaid-ts.js'

let dir = ''
beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-crossval-0910-')))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/a.ts'), 'export class A {}\n')
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({ include: ['src'], files: ['src/gone.ts'] }),
  )
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

/** What `run` threw, which is to be eess's configuration error, as text. */
function refused(run: () => unknown): string {
  let thrown: unknown
  try {
    run()
  } catch (error) {
    thrown = error
  }
  expect(isArchConfigError(thrown)).toBe(true)
  const said = String(thrown)
  expect(said).toContain('(source-file-not-read): ')
  expect(said).not.toContain('rule-kind-not-ported')
  expect(said).not.toContain('JavaScript engine')
  return said
}

const DIAGRAM = 'classDiagram\n  class A\n'

describe('a binding over a project with a source file that cannot be read (bug 0910)', () => {
  it.each(['throw', 'warn', 'return'] as const)(
    'is refused by the file under report: %s',
    (report) => {
      const p = project(join(dir, 'tsconfig.json'))
      const said = refused(() => diagramMatchesCode(diagram(DIAGRAM), p, { report }))
      expect(said).toContain(`open '${join(dir, 'src/gone.ts')}'`)
    },
  )

  // Root reads a file whatever its mode. eess-ts's own tests fail where CI runs as root.
  it.skipIf(process.getuid?.() === 0)(
    'is refused by a file this user may not read, each binding (skipped for root)',
    () => {
      const file = join(dir, 'locked/b.ts')
      mkdirSync(join(dir, 'locked'))
      writeFileSync(join(dir, 'locked/tsconfig.json'), JSON.stringify({ include: ['*.ts'] }))
      writeFileSync(file, 'export class B {}\n')
      chmodSync(file, 0o000)
      const p = () => project(join(dir, 'locked/tsconfig.json'))
      const adrs = corpusFromText({ 'adr/001-a.md': '# ADR-001: A\n' })
      for (const run of [
        () => diagramMatchesCode(diagram(DIAGRAM), p()),
        () => adrCitationsResolve(adrs, p()),
      ])
        expect(refused(run)).toContain(`EACCES: permission denied, open '${file}'`)
    },
  )
})
