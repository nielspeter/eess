import { describe, it, expect } from 'vitest'
import { ArchConfigError } from '@nielspeter/eess'
import { corpusFromText, links, mentions, type AnchorRule, type MdMention } from '../src/index.js'

/**
 * Bug 1136: `mentions(c, { pattern, resolve: { anchorRule } })` handed the author's functions each
 * link's target as GitHub's ids make it, whatever the caller's `ids` answered: the targets were made
 * while `ids` had not been answered yet, and kept.
 */

/** A mention linked to `to`: by default GitHub's id of the heading it means. */
const linked = (to = '#two-words') =>
  corpusFromText({
    'a.md': `# A\n\n<a id="kept"></a>\n\n## Two Words\n\nSee [plan 1](${to}).\n`,
  })

const under = (ids: AnchorRule['ids'], more: Partial<AnchorRule> = {}) => ({
  anchorRule: { name: 'mine', ids, keepsHtmlAnchor: () => false, ...more },
})

/** The fragment of the mention's target, as an author's function reads it. */
function fragmentOf(m: MdMention): string {
  const target = m.link?.target
  return target?.kind === 'self' ? String(target.fragment?.kind) : 'no target in its own document'
}

/** A rule by a predicate over the target, one by a condition, and the fragments each was handed. */
function rules(ids: AnchorRule['ids'], more: Partial<AnchorRule> = {}, to?: string) {
  const handed: string[] = []
  const missed = (m: MdMention): boolean => {
    const fragment = fragmentOf(m)
    handed.push(fragment)
    return fragment !== 'found'
  }
  const all = () => mentions(linked(to), { pattern: /plan \d/g, resolve: under(ids, more) })
  const predicate = all()
    .that()
    .satisfy({ description: 'link to no anchor', test: missed })
    .should()
    .notExist()
  const condition = all()
    .should()
    .satisfy({
      description: 'link to an anchor',
      evaluate: (ms, ctx) =>
        ms.filter(missed).map((m) => ({
          rule: ctx.rule,
          element: m.text,
          file: m.doc.relPath,
          line: m.line,
          message: `${m.text} links to no anchor`,
        })),
    })
  return { handed, rules: { predicate, condition } }
}

/** A function with the type `F` that answers `answer`, whatever its type says. */
function answering<F>(answer: unknown): F
function answering(answer: unknown): () => unknown {
  return () => answer
}

describe.each(['predicate', 'condition'] as const)("a %s over a mention's target", (kind) => {
  it.each([
    ["ids the author's renderer makes", () => ['h0', 'h1'], 'absent', 1],
    ['the id the link names', () => ['a', 'two-words'], 'found', 0],
  ])('is handed it as %s say', (_, ids, fragment, found) => {
    const r = rules(ids)
    expect(r.rules[kind].violations()).toHaveLength(found)
    expect(new Set(r.handed)).toEqual(new Set([fragment]))
    // The same question to the same option of `links()`, which the guide says it is.
    expect(links(linked()).should().resolve(under(ids)).violations()).toHaveLength(found)
  })

  // Each is asked once `ids` has answered: the targets are made of all the rule's answers, or not handed on.
  it.each<[string, string, Partial<AnchorRule>]>([
    ['an alias of an id', '#p-h1', { aliases: (id) => [`p-${id}`] }],
    ['an HTML anchor the renderer keeps', '#kept', { keepsHtmlAnchor: () => true }],
  ])('is handed it as found for %s, and as absent without', (_, to, more) => {
    const ids: AnchorRule['ids'] = (headings) => headings.map((_, i) => `h${i}`)
    for (const [answers, fragment, found] of [
      [more, 'found', 0],
      [{}, 'absent', 1],
    ] as const) {
      const r = rules(ids, answers, to)
      expect(r.rules[kind].violations()).toHaveLength(found)
      expect(r.handed).toEqual([fragment])
      const same = links(linked(to)).should().resolve(under(ids, answers))
      expect(same.violations()).toHaveLength(found)
    }
  })

  it.each([
    ['false', false, '`false`'],
    ['null', null, '`null`'],
    ['a list that holds null', ['a', null], 'a list that holds `null`'],
  ])('is never handed one where `ids` answers %s: the rule is refused', (_, answer, shown) => {
    const r = rules(answering<AnchorRule['ids']>(answer))
    const refusal = `(value-not-data): \`ids\` of the mine anchor rule (\`anchorRule\`) answered ${shown} for the 2 headings of a.md.`
    const rule = r.rules[kind]
    for (const door of [() => rule.violations(), () => rule.check(), () => rule.warn()])
      expect(door).toThrow(refusal)
    expect(r.handed).toEqual([])
  })

  it('is never handed one where `ids` answers one id for two headings', () => {
    const r = rules(() => ['h0'])
    expect(() => r.rules[kind].violations()).toThrow(ArchConfigError)
    expect(() => r.rules[kind].violations()).toThrow(
      'anchors: the mine rule gave 1 ids for the 2 headings of a.md; it must give one id per heading, in order.',
    )
    expect(r.handed).toEqual([])
  })
})

describe("select() by a predicate over a mention's target", () => {
  it("selects by the ids the author's rule makes", () => {
    const selected = (ids: AnchorRule['ids']) =>
      mentions(linked(), { pattern: /plan \d/g, resolve: under(ids) })
        .that()
        .satisfy({ description: 'link to no anchor', test: (m) => fragmentOf(m) !== 'found' })
        .select({ label: 'mention', identify: (m) => ({ name: m.text }) }).elements
    expect(selected(() => ['h0', 'h1'])).toHaveLength(1)
    expect(selected(() => ['a', 'two-words'])).toHaveLength(0)
  })
})
