/**
 * The kernel's own rule, `correspondence()`, and `files()`, written in TypeScript over
 * `fixtures/a-correspondence`. The same rules are written in Python
 * (`packages/crossvalidate/python/tests/test_correspondence.py`, plan 1075), and both are held to
 * one file of answers, `fixtures/a-correspondence/expected.json`: what each rule found and how much
 * it examined. A rule in one language alone is red in the other.
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import { correspondence, type CollectResult, type Selection } from '@nielspeter/eess'
import { corpus, docs, links, sections } from '@nielspeter/eess-md'
import { features, scenarios } from '@nielspeter/eess-gherkin'
import { classes, diagram } from '@nielspeter/eess-mermaid'
import { files, type FileEntry } from '../src/files.js'

const root = join(dirname(fileURLToPath(import.meta.url)), 'fixtures/a-correspondence')

/** A row of an index of the records, as its author would have read it out of a table. */
interface Row {
  readonly number: string
  readonly line: number
  readonly needs: readonly string[]
}
const ROWS: readonly Row[] = [
  { number: '001', line: 3, needs: ['002', '003'] },
  { number: '002', line: 4, needs: [] },
  { number: '003', line: 5, needs: [] },
]
const rows = (elements: readonly Row[] = ROWS): Selection<Row> => ({
  elements,
  label: 'index row',
  identify: (row) => ({ name: row.number, file: 'README.md', line: row.line }),
})
const numberOf = (file: FileEntry): string => file.path.slice(4, 7)
const adrs = (glob = 'adr/*.md'): Selection<FileEntry> =>
  files({
    glob,
    cwd: root,
    label: 'ADR file',
    identify: (file) => ({ name: numberOf(file), file: file.path, line: 1 }),
  })
/** The records a file says it needs: its lines `Needs: 002`. */
const needs = (file: FileEntry): string[] =>
  [...readFileSync(file.absPath, 'utf8').matchAll(/^Needs: (\d+)$/gm)].map((m) => m[1] ?? '')
const isRow = (element: Row | FileEntry): element is Row => 'number' in element

// A side that is what a rule of a dialect selects (`select()`): read as it is called, each element the dialect's own.
const pages = () => corpus({ roots: ['docs/**'], cwd: root })
const specs = () => features({ roots: ['specs/**'], cwd: root })
/** The number of the record a link leads to: `../adr/001-toolchain.md`. */
const linked = (url: string): string => /(\d+)-[^/]*$/.exec(url)?.[1] ?? url
/** A title as a class is named after it: `The toolchain` is `Toolchain`. */
const classOf = (title: string): string =>
  title.replace(/^(The|An?) /, '').replace(/^./, (first) => first.toUpperCase())

const RULES: Record<string, () => CollectResult> = {
  'complete-both-ways': () =>
    correspondence({ left: rows(), right: adrs() }).should().beComplete().violations(),
  'complete-left-to-right': () =>
    correspondence({ left: rows(), right: adrs() })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .violations(),
  'complete-right-to-left': () =>
    correspondence({ left: rows(), right: adrs() })
      .beComplete({ direction: 'right-to-left' })
      .violations(),
  'keyed-by-one-function': () =>
    correspondence({
      left: rows(),
      right: adrs(),
      keyBy: (element) => String(Number(isRow(element) ? element.number : numberOf(element)) % 2),
    })
      .should()
      .beComplete()
      .violations(),
  'keyed-by-a-function-for-each-side': () =>
    correspondence({
      left: rows(),
      right: adrs(),
      keyBy: { left: (row) => `adr/${row.number}`, right: (file) => file.path.slice(0, 7) },
    })
      .should()
      .beComplete()
      .violations(),
  'matched-by-a-function': () =>
    correspondence({
      left: rows(),
      right: adrs(),
      // The first row matches every file with an odd number, which is two of them.
      matchBy: (row, file) =>
        row.number === '001' ? Number(numberOf(file)) % 2 === 1 : row.number === numberOf(file),
    })
      .should()
      .beComplete()
      .violations(),
  'with-what-to-do': () =>
    correspondence({
      left: rows(),
      right: adrs(),
      suggest: {
        left: (info, right) =>
          `write ${right.label} ${info.name}, beside the ${String(right.elements.length)} there`,
        right: (info, left) => `add ${info.name} to the ${left.label}s`,
      },
    })
      .should()
      .beComplete()
      .violations(),
  'relations-kept': () =>
    correspondence({ left: rows(), right: adrs() })
      .should()
      .preserveRelations({ left: (row) => row.needs, right: needs })
      .violations(),
  'complete-and-relations-kept': () =>
    correspondence({ left: rows(), right: adrs() })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .andShould()
      .preserveRelations({ left: (row) => row.needs, right: needs })
      .violations(),
  'named-and-explained': () =>
    correspondence({ left: rows(), right: adrs() })
      .should()
      .beComplete()
      .rule({
        id: 'adr/index-is-whole',
        because: 'the index is how a record is found',
        suggestion: 'add the row or the file',
      })
      .violations(),
  'one-waived': () =>
    correspondence({ left: rows(), right: adrs() })
      .should()
      .beComplete()
      .excluding('003')
      .violations(),
  'two-sides-of-nothing': () =>
    correspondence({ left: rows([]), right: adrs('adr/9*.md') })
      .should()
      .beComplete()
      .violations(),
  'declared-to-hold-something-and-holding-nothing': () =>
    correspondence({ left: rows([]), right: adrs('adr/9*.md') })
      .should()
      .beComplete()
      .expectNonEmpty()
      .violations(),
  'a-side-read-from-a-folder-of-nothing': () =>
    correspondence({ left: rows(), right: adrs('empty/*.md') })
      .should()
      .beComplete()
      .violations(),
  'the-links-of-a-page-and-the-files': () =>
    correspondence({
      left: links(pages()).select({
        label: 'linked record',
        identify: (link) => ({ name: linked(link.url), file: link.doc.relPath, line: link.line }),
      }),
      right: adrs(),
    })
      .should()
      .beComplete()
      .violations(),
  'the-documents-of-a-corpus-and-the-files': () =>
    correspondence({
      left: docs(corpus({ roots: ['adr/**'], cwd: root })).select({
        label: 'record',
        identify: (doc) => ({ name: doc.relPath, file: doc.relPath, line: 1 }),
      }),
      right: adrs(),
      keyBy: { left: (doc) => doc.relPath, right: (file) => file.path },
    })
      .should()
      .beComplete()
      .violations(),
  'the-sections-of-a-page-and-the-scenarios': () =>
    correspondence({
      left: sections(pages()).select({
        label: 'section',
        identify: (section) => ({
          name: section.name,
          file: section.doc.relPath,
          line: section.line,
        }),
      }),
      right: scenarios(specs()).select({
        label: 'scenario',
        identify: (scenario) => ({
          name: scenario.title,
          file: 'specs/records.feature',
          line: scenario.line,
        }),
      }),
    })
      .should()
      .beComplete()
      .violations(),
  'the-scenarios-with-a-tag-and-the-classes-of-a-diagram': () =>
    correspondence({
      left: scenarios(specs())
        .that()
        .haveTag('decided')
        .select({ label: 'decided scenario', identify: (scenario) => ({ name: scenario.title }) }),
      right: classes(diagram(join(root, 'records.mmd'))).select({
        label: 'class',
        identify: (drawn) => ({ name: drawn.name, file: 'records.mmd', line: 1 }),
      }),
      keyBy: { left: (scenario) => classOf(scenario.title), right: (drawn) => drawn.name },
    })
      .should()
      .beComplete()
      .violations(),
  'one-element-given-twice': () =>
    correspondence({ left: rows([...ROWS, ...ROWS.slice(0, 1)]), right: adrs() })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .violations(),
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
    because: v.because ?? null,
    suggestion: placed(v.suggestion),
  })),
})

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null
const read: unknown = JSON.parse(readFileSync(join(root, 'expected.json'), 'utf8'))
/** What each rule found, by its name: written by this test's rules, and read by both languages. */
const expected: Record<string, unknown> = isRecord(read) ? read : {}

describe('a correspondence, in TypeScript and in Python', () => {
  it('every rule the two languages write has its answer in the file, and no other', () => {
    expect(Object.keys(expected).sort()).toEqual(Object.keys(RULES).sort())
    // The file is no list of passes, nor an empty one: most of its rules find something.
    const finding = Object.values(expected).filter((said) => {
      const found: unknown = isRecord(said) ? said['findings'] : undefined
      return Array.isArray(found) && found.length > 0
    })
    expect(finding.length).toBeGreaterThanOrEqual(15)
  })

  it.each(Object.keys(RULES))('%s finds what the file says', (name) => {
    const rule = RULES[name]
    expect(rule).toBeDefined()
    expect(rule === undefined ? undefined : answered(rule())).toEqual(expected[name])
  })
})
