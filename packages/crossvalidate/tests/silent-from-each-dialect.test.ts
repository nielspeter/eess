import { afterEach, describe, expect, it } from 'vitest'
import fs from 'node:fs'
import path from 'node:path'
import { isArchRuleError, silent } from '@nielspeter/eess'
import type { Selection } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import * as mdTs from '../src/md-ts.js'
import * as mdMermaid from '../src/md-mermaid.js'
import * as mermaidTs from '../src/mermaid-ts.js'
import * as gherkin from '@nielspeter/eess-gherkin'
import * as md from '@nielspeter/eess-md'
import * as mermaid from '@nielspeter/eess-mermaid'
import * as ts from '@nielspeter/eess-ts'

/**
 * ADR-028 clause 6: the finding for an entry of `.excluding()` that matches nothing tells its author to
 * write `silent(pattern, reason)`. An author who installed one dialect can write that only where the
 * dialect's own package exports it (plan 0089), so each is asked by its package name, as built (this
 * package's own entries, by their source, for the rules below: its types cannot name themselves).
 *
 * Here because this package is the one that sees every dialect.
 */

const PACKAGES = path.resolve(import.meta.dirname, '../..')
const WHY = 'only the web workspace has one'

afterEach(resetCommentSuppression)

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null
}

/** The entry points a package publishes for a rule file: those with types, and not the family's own. */
function entries(folder: string): string[] {
  const manifest: unknown = JSON.parse(
    fs.readFileSync(path.join(PACKAGES, folder, 'package.json'), 'utf8'),
  )
  if (!isRecord(manifest) || !isRecord(manifest['exports'])) return []
  return Object.entries(manifest['exports']).flatMap(([name, entry]) =>
    isRecord(entry) && 'types' in entry && name !== './internal'
      ? [`${String(manifest['name'])}${name.slice(1)}`]
      : [],
  )
}

/** Whether what an entry point exports gives an author a rule that takes `.excluding()`. */
function givesARule(exported: Record<string, unknown>): boolean {
  if ('correspondence' in exported) return true
  return Object.values(exported).some((value) => {
    if (typeof value !== 'function') return false
    const proto: unknown = value.prototype
    return isRecord(proto) && 'excluding' in proto
  })
}

describe('silent() is written from the package an author installed (ADR-028 clause 6)', () => {
  it('each entry point that gives a rule exports it, or its package does at the root', async () => {
    const without: string[] = []
    const giving: string[] = []
    for (const folder of fs.readdirSync(PACKAGES)) {
      if (!fs.existsSync(path.join(PACKAGES, folder, 'package.json'))) continue
      const names = entries(folder)
      const root = names.find((name) => name.split('/').length === 2)
      for (const name of names) {
        const exported: unknown = await import(name)
        if (!isRecord(exported) || !givesARule(exported)) continue
        giving.push(name)
        const ofRoot: unknown = root === undefined ? {} : await import(root)
        const found = [exported, ofRoot].some((from) => isRecord(from) && from['silent'] === silent)
        if (!found) without.push(name)
      }
    }
    expect(without).toEqual([])
    // Every package of the family that gives a rule was asked.
    expect(giving).toEqual(
      expect.arrayContaining([
        '@nielspeter/eess',
        '@nielspeter/eess-crossvalidate/md-mermaid',
        '@nielspeter/eess-crossvalidate/md-ts',
        '@nielspeter/eess-crossvalidate/mermaid-ts',
        '@nielspeter/eess-gherkin',
        '@nielspeter/eess-md',
        '@nielspeter/eess-mermaid',
        '@nielspeter/eess-ts',
      ]),
    )
  })

  /** The entries `run` says exclude nothing. */
  const said = (run: () => void): string[] => {
    try {
      run()
    } catch (err) {
      if (!isArchRuleError(err)) throw err
      return err.violations.map((v) => v.element)
    }
    return []
  }

  const classes = (label: string): Selection<string> => ({
    label,
    elements: ['Order'],
    identify: (name) => ({ name }),
  })
  /** The kernel's own rule, from an entry point of this package. */
  const paired = (from: Pick<typeof mdTs, 'correspondence' | 'silent'>) =>
    from
      .correspondence({ left: classes('diagram'), right: classes('code') })
      .should()
      .beComplete()
      .excluding(from.silent('Gone', WHY), 'Plain')
      .rule({ id: 'demo/pairs' })

  it.each([
    [
      'eess-ts',
      () =>
        ts
          .modules(ts.project(path.join(import.meta.dirname, 'fixtures/calc/tsconfig.json')))
          .should()
          .notImportFrom('**/nowhere/**')
          .excluding(ts.silent('Gone', WHY), 'Plain')
          .rule({ id: 'demo/ts' }),
    ],
    [
      'eess-md',
      () =>
        md
          .links(md.corpusFromText({ 'a.md': '# A\n\n[a](./a.md)\n' }))
          .should()
          .resolve()
          .excluding(md.silent('Gone', WHY), 'Plain')
          .rule({ id: 'demo/md' }),
    ],
    [
      'eess-mermaid',
      () =>
        mermaid
          .classes(mermaid.diagram('classDiagram\nclass Order'))
          .should()
          .notExist()
          .excluding('Order', mermaid.silent('Gone', WHY), 'Plain')
          .expectAllExcluded()
          .rule({ id: 'demo/mermaid' }),
    ],
    [
      'eess-gherkin',
      () =>
        gherkin
          .scenarios(
            gherkin.features({
              cwd: PACKAGES,
              roots: ['gherkin/tests/fixtures/same-title-a.feature'],
            }),
          )
          .should()
          .haveUniqueTitles()
          .excluding(gherkin.silent('Gone', WHY), 'Plain')
          .rule({ id: 'demo/gherkin' }),
    ],
    ['eess-crossvalidate/md-ts', () => paired(mdTs)],
    ['eess-crossvalidate/md-mermaid', () => paired(mdMermaid)],
    ['eess-crossvalidate/mermaid-ts', () => paired(mermaidTs)],
  ])('a rule of %s takes it, and is told of the plain entry beside it alone', (_, rule) => {
    expect(said(() => rule().check())).toEqual(["'Plain'"])
  })
})
