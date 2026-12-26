/**
 * The functions of a rule's author that eess-crossvalidate takes (`entity`, `extract`), asked from
 * TypeScript over `fixtures/authors-functions`. The same calls are written in Python
 * (`packages/crossvalidate/python/tests/test_crossvalidate_functions.py`, plan 0686 task 120), and
 * both are held to one file of answers, `fixtures/authors-functions/expected.json`: what each call
 * found and how much it examined. A call in one language alone is red in the other.
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import type { CollectResult } from '@nielspeter/eess'
import { corpus, type MdDocument } from '@nielspeter/eess-md'
import { features } from '@nielspeter/eess-gherkin'
import { tableErAgree } from '../src/md-mermaid-er.js'
import { scenarioCitationsResolve, type ExtractedCitation } from '../src/md-gherkin.js'

const root = join(dirname(fileURLToPath(import.meta.url)), 'fixtures/authors-functions')
const docs = () => corpus({ roots: ['docs/**'], cwd: root })
const specs = () => features({ roots: ['specs/**'], cwd: root })
const table = { section: /Properties/, name: /^Property$/, type: /^Type$/ }

const fromHeading = (doc: MdDocument): string | undefined =>
  /^# Entity: (.+)$/m.exec(doc.text)?.[1]?.replace(/\s+/g, '')
const BY_PATH = new Map([
  ['docs/job.md', 'JobSchedule'],
  ['docs/notes.md', 'Note'],
])
/** A story is cited as `(story: specs/jobs.feature # Retry)`, the title where it names a scenario. */
const stories = (line: string): ExtractedCitation[] =>
  [...line.matchAll(/\(story: ([^\s#)]+)(?: # ([^)]+))?\)/g)].map((m) =>
    m[2] === undefined ? { path: m[1] ?? '' } : { path: m[1] ?? '', title: m[2] },
  )

const CALLS: Record<string, () => CollectResult> = {
  'entity-from-the-heading': () =>
    tableErAgree(docs(), { table, entity: fromHeading, report: 'return' }),
  'entity-by-the-path': () =>
    tableErAgree(docs(), { table, entity: (doc) => BY_PATH.get(doc.relPath), report: 'return' }),
  'entity-by-the-sections': () =>
    tableErAgree(docs(), {
      table,
      entity: (doc) => (doc.sections.some((s) => s.name === 'Entity: User') ? 'User' : undefined),
      report: 'return',
    }),
  'entity-nobody-drew': () =>
    tableErAgree(docs(), { table, entity: () => 'Nobody', report: 'return' }),
  'entity-of-no-document': () =>
    tableErAgree(docs(), { table, entity: () => undefined, report: 'return' }),
  'entity-in-some-documents': () =>
    tableErAgree(docs(), { table, docs: 'docs/n*.md', entity: () => 'Note', report: 'return' }),
  'extract-stories': () =>
    scenarioCitationsResolve(docs(), specs(), { extract: stories, report: 'return' }),
  'extract-nothing': () =>
    scenarioCitationsResolve(docs(), specs(), { extract: () => [], report: 'return' }),
  'extract-in-some-documents': () =>
    scenarioCitationsResolve(docs(), specs(), {
      dir: 'docs/u*.md',
      extract: stories,
      report: 'return',
    }),
}

/** A text of the answer, the fixture's folder written as `<root>`. */
const placed = (text: string | undefined): string | null =>
  text === undefined ? null : text.replaceAll(root, '<root>')

const answered = (found: CollectResult): unknown => ({
  examined: found.examined,
  findings: found.map((v) => ({
    ruleId: v.ruleId ?? null,
    element: placed(v.element),
    file: placed(v.file),
    line: v.line,
    message: placed(v.message),
  })),
})

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null
const read: unknown = JSON.parse(readFileSync(join(root, 'expected.json'), 'utf8'))
/** What each call found, by its name: written by this test's calls, and read by both languages. */
const expected: Record<string, unknown> = isRecord(read) ? read : {}

describe("a function of the author's, in TypeScript and in Python", () => {
  it('every call the two languages make has its answer in the file, and no other', () => {
    expect(Object.keys(expected).sort()).toEqual(Object.keys(CALLS).sort())
    // The file is no list of passes, nor an empty one: most of its calls find something.
    const finding = Object.values(expected).filter((said) => {
      const found: unknown = isRecord(said) ? said['findings'] : undefined
      return Array.isArray(found) && found.length > 0
    })
    expect(finding.length).toBeGreaterThanOrEqual(7)
  })

  it.each(Object.keys(CALLS))('%s finds what the file says', (name) => {
    const call = CALLS[name]
    expect(call).toBeDefined()
    expect(call === undefined ? undefined : answered(call())).toEqual(expected[name])
  })
})
