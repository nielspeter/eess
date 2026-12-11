/**
 * Bug 0679: a mention eess-md cannot read is shown to a predicate with every fact it cannot know
 * unknown, and under `keepBackticks` that includes `codeGroups`. A predicate that reads it cannot
 * judge the mention, so the rule reports it as unread in both directions, where the predicate used
 * to read `undefined`, decide the mention out, and pass. Every row drives the public entry point
 * over `corpusFromText`.
 */
import { describe, it, expect } from 'vitest'
import { corpusFromText, mentions, type MdMention } from '../../src/index.js'

const UNREAD =
  '"ADR-0016" sits in a reference-style link\'s text, which this rule does not read, so this rule cannot judge it. It is why this rule examined nothing.'

const corpus = (): ReturnType<typeof corpusFromText> =>
  corpusFromText({
    'docs/a.md': 'Ref [`ADR-0016`][r] link.\n\n[r]: x.md\n',
    'x.md': '# x\n',
  })

const said = (
  keepBackticks: boolean,
  description: string,
  test: (m: MdMention) => boolean,
): string[] =>
  mentions(corpus(), { pattern: /(?<n>ADR-\d{4})/g, keepBackticks })
    .that()
    .satisfy({ description, test })
    .should()
    .notExist()
    .rule({ id: 'p' })
    .violations()
    .map((v) => v.message)

describe('bug 0679: an unread mention cannot say which groups are code', () => {
  it('a predicate that requires a group in code reports the unread mention, not a pass', () => {
    expect(said(true, 'n in code', (m) => (m.codeGroups ?? []).includes('n'))).toEqual([UNREAD])
  })

  it('a predicate that requires a group outside code reports it the same way', () => {
    expect(said(true, 'n not in code', (m) => !(m.codeGroups ?? []).includes('n'))).toEqual([
      UNREAD,
    ])
  })

  it('without keepBackticks no mention has codeGroups, so the predicate decides it as before', () => {
    expect(said(false, 'n in code', (m) => (m.codeGroups ?? []).includes('n'))).toEqual([])
  })
})
