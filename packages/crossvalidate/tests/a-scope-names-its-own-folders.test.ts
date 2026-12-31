import path from 'node:path'
import { describe, it, expect } from 'vitest'
import { corpus } from '@nielspeter/eess-md'
import { diagram } from '@nielspeter/eess-mermaid'
import { project } from '@nielspeter/eess-ts'
import { diagramMatchesCode } from '../src/mermaid-ts.js'
import { embeddedDiagramsMatchCode } from '../src/md-mermaid.js'

/**
 * Bug 1126, by the other door: `scope` is asked of the folder a class's file lies in, as
 * `resideInFolder` is, and `src/core/*\/**` left out the classes of the files directly in each folder
 * of `core`. A diagram that lacked them agreed with the code, and one that held them did not.
 *
 * The fixture holds one class for each file: `core/root`, `core/db/pool`, `core/http/backend` and
 * `core/http/generated/client`.
 */
const cwd = path.resolve(import.meta.dirname, 'fixtures/folder-scope')
const p = project(path.join(cwd, 'tsconfig.json'))
const scope = 'src/core/*/**'

const holding = (...classes: string[]) =>
  diagram(`classDiagram\n${classes.map((name) => `  class ${name}\n`).join('')}`)
const said = (found: readonly { message: string }[]) => found.map((v) => v.message).sort()

describe('the scope of a diagram, where its last level ends in a star (bug 1126)', () => {
  it('finds each class the diagram lacks, of the files directly in a folder too', () => {
    const found = diagramMatchesCode(holding('Client'), p, { scope, report: 'return' })
    expect(said(found)).toEqual([
      expect.stringContaining('TS class "Backend" has no matching diagram class'),
      expect.stringContaining('TS class "Pool" has no matching diagram class'),
    ])
  })

  it('finds the classes the diagram holds, and leaves out what the scope does not name', () => {
    const all = holding('Backend', 'Client', 'Pool')
    expect(said(diagramMatchesCode(all, p, { scope, report: 'return' }))).toEqual([])
    const outside = diagramMatchesCode(all, p, { scope: `!${scope}`, report: 'return' })
    expect(said(outside)).toContainEqual(
      expect.stringContaining('TS class "Root" has no matching diagram class'),
    )
    expect(outside).toHaveLength(4)
  })

  it('reads the scope of the diagrams in a corpus the same way', () => {
    const docs = corpus({ roots: ['docs/*.md'], cwd })
    const found = embeddedDiagramsMatchCode(docs, p, {
      scope,
      completeness: 'both',
      report: 'return',
    })
    expect(said(found)).toEqual([])
  })
})

describe('the scope of a diagram, in braces (bug 1225)', () => {
  // Each of the two by itself names the files directly in its folder, and in braces it did not.
  it.each([
    ['two folders of the project', '{src/core/http/**,src/core/db/**}'],
    ['two absolute ones', `{${cwd}/src/core/http/**,${cwd}/src/core/db/**}`],
    ['their one end outside the braces', '{src/core/http,src/core/db}/**'],
  ])('%s', (_, braces) => {
    const found = diagramMatchesCode(holding('Client'), p, { scope: braces, report: 'return' })
    expect(said(found)).toEqual([
      expect.stringContaining('TS class "Backend" has no matching diagram class'),
      expect.stringContaining('TS class "Pool" has no matching diagram class'),
    ])
  })
})
