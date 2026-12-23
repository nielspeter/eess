// Bug 0910: a source file the tsconfig takes in and eess could not read was a file with no class, so a
// binding over the project missed what is in it and said nothing. The project is refused, by the file.
// A file `files` names and the disk does not hold is such a file for any user, on any system.
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { isArchConfigError, project } from '@nielspeter/eess-ts'
import { diagram } from '@nielspeter/eess-mermaid'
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

describe('a binding over a project with a source file that cannot be read (bug 0910)', () => {
  it.each(['throw', 'warn', 'return'] as const)(
    'is refused by the file under report: %s',
    (report) => {
      let thrown: unknown
      try {
        diagramMatchesCode(
          diagram('classDiagram\n  class A\n'),
          project(join(dir, 'tsconfig.json')),
          {
            report,
          },
        )
      } catch (error) {
        thrown = error
      }
      expect(isArchConfigError(thrown)).toBe(true)
      expect(String(thrown)).toContain(`open '${join(dir, 'src/gone.ts')}'`)
    },
  )
})
