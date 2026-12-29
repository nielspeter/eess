import { describe, it, expect } from 'vitest'
import { ArchConfigError } from '@nielspeter/eess'
import { corpusFromText, docs, links, type AnchorRule } from '../src/index.js'

/**
 * Bug 1122: a caller's anchor rule whose `ids`, and a field's `split`, that answer anything but a list
 * of texts refuse the rule by name. Read as "not answered", `ids` left the links judged by GitHub's ids
 * and `split` left the value unsplit, for good, and a rule passed by a function that judged nothing.
 */

// The answers below are ones TypeScript's types forbid, so the function is typed loosely on purpose:
// that is how a rule file in JavaScript, or one whose answer comes from untyped data, reaches them.
/** A function with the type `F` that answers `answer`, whatever its type says. */
function answering<F>(answer: unknown): F
function answering(answer: unknown): () => unknown {
  return () => answer
}

describe("an anchor rule's `ids`", () => {
  /** The link's fragment is GitHub's id of the heading; the caller's rule makes other ids. */
  const linked = () => corpusFromText({ 'a.md': '# A\n\n## Two Words\n\n[x](#two-words)\n' })
  const under = (ids: AnchorRule['ids'], c = linked()) =>
    links(c)
      .should()
      .resolve({ anchorRule: { name: 'mine', ids, keepsHtmlAnchor: () => false } })

  const TAKES =
    "It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function."

  it('a list of texts judges the links by the ids it gives', () => {
    const other = under((headings) => headings.map((_, i) => `h${i}`)).violations()
    expect(other.map((v) => v.message)).toEqual([
      'broken fragment: "#two-words" is no heading or anchor in this document under the mine anchor rule',
    ])
    const same = under(() => ['a', 'two-words']).violations()
    expect([same.examined, same.length]).toEqual([1, 0])
  })

  it('another number of ids than headings is still a configuration error', () => {
    expect(() => under(() => ['a']).violations()).toThrow(ArchConfigError)
    expect(() => under(() => ['a']).violations()).toThrow(
      'anchors: the mine rule gave 1 ids for the 2 headings of a.md; it must give one id per heading, in order.',
    )
  })

  it.each([
    ['false', false, '`false`'],
    ['true', true, '`true`'],
    ['null', null, '`null`'],
    ['undefined', undefined, 'nothing (`undefined`)'],
    ['a text', 'x', 'the text "x"'],
    ['a text of as many letters as headings', 'xy', 'the text "xy"'],
    ['a number', 2, 'the number 2'],
    ['an object', { 0: 'a', 1: 'b' }, 'an object'],
    ['a Set of texts', new Set(['a', 'b']), 'an object'],
    ['a list that holds numbers', [1, 2], 'a list that holds the number 1'],
    ['a list that holds null', ['a', null], 'a list that holds `null`'],
  ])('%s refuses the rule', (_, answer, shown) => {
    const rule = under(answering<AnchorRule['ids']>(answer))
    const refusal = `(value-not-data): \`ids\` of the mine anchor rule (\`anchorRule\`) answered ${shown} for the 2 headings of a.md. ${TAKES}`
    expect(() => rule.violations()).toThrow(refusal)
    expect(() => rule.check()).toThrow(refusal)
    expect(() => rule.warn()).toThrow(refusal)
  })

  it('a link to what a member that is no text writes out as does not pass', () => {
    const c = corpusFromText({ 'a.md': '# A\n\n## Two Words\n\n[x](#2)\n' })
    expect(() => under(answering<AnchorRule['ids']>([1, 2]), c).violations()).toThrow(
      '(value-not-data)',
    )
  })

  it('is refused under haveLiveTargets too', () => {
    const rule = links(linked())
      .should()
      .haveLiveTargets({
        anchorRule: {
          name: 'mine',
          ids: answering<AnchorRule['ids']>(false),
          keepsHtmlAnchor: () => false,
        },
      })
    expect(() => rule.violations()).toThrow('(value-not-data): `ids` of the mine anchor rule')
  })
})

describe("an anchor rule's `aliases` (bug 1137)", () => {
  type Aliases = NonNullable<AnchorRule['aliases']>
  /** A link to `#to`, under a rule whose ids are `h0` and `h1`. */
  const to = (fragment: string, aliases: Aliases) =>
    links(corpusFromText({ 'a.md': `# A\n\n## Two Words\n\n[x](#${fragment})\n` }))
      .should()
      .resolve({
        anchorRule: {
          name: 'mine',
          ids: (headings) => headings.map((_, i) => `h${i}`),
          aliases,
          keepsHtmlAnchor: () => false,
        },
      })

  it('a list of texts is the other fragments an id answers to', () => {
    expect(to('p-h1', (id) => [`p-${id}`]).violations()).toHaveLength(0)
    expect(to('q-h1', (id) => [`p-${id}`]).violations()).toHaveLength(1)
  })

  it.each([
    ['an empty list', []],
    ['null', null],
    ['undefined', undefined],
  ])('%s is no alias', (_, answer) => {
    const aliases = answering<Aliases>(answer)
    expect(to('h1', aliases).violations()).toHaveLength(0)
    expect(to('p-h1', aliases).violations()).toHaveLength(1)
  })

  it.each([
    ['a list that holds a number', [1], '1', 'a list that holds the number 1'],
    ['a list that holds null', [null], 'null', 'a list that holds `null`'],
    ['false', false, 'h1', '`false`'],
    ['a text', 'h1', 'h1', 'the text "h1"'],
    ['a Set of texts', new Set(['p-h1']), 'p-h1', 'an object'],
  ])('%s refuses the rule', (_, answer, fragment, shown) => {
    const rule = to(fragment, answering<Aliases>(answer))
    const refusal = `(value-not-data): \`aliases\` of the mine anchor rule (\`anchorRule\`) answered ${shown} for the id "h0". It answers a list of texts, the other fragments the id answers to, and an empty list for none. An answer of another kind is not read as no alias, nor a member of it as the text it is written out as, since the links would be judged by aliases their author did not write: correct the function.`
    for (const door of [() => rule.violations(), () => rule.check(), () => rule.warn()])
      expect(door).toThrow(refusal)
  })
})

describe("a field's `split`", () => {
  type Split = (value: string) => readonly string[]
  /** The value "a, bad" satisfies `oneOf` whole; its part "bad" does not. */
  const tags = (split: Split) =>
    docs(corpusFromText({ 'n.md': '# N\n\n**Tags:** a, bad\n' }))
      .should()
      .haveField({ label: 'Tags', forms: ['bold'], split, oneOf: /^a(, bad)?$/ })

  it('a list is the values, an empty list no value, and a member that is no text is written out', () => {
    expect(
      tags((v) => v.split(', '))
        .violations()
        .map((v) => v.message),
    ).toEqual(["'bad' (Tags, line 3) does not match /^a(, bad)?$/"])
    expect(tags(() => ['a']).violations()).toHaveLength(0)
    expect(
      tags(() => [])
        .violations()
        .map((v) => v.message),
    ).toEqual(['Tags at line 3 has no value this rule can read'])
    expect(
      tags(answering<Split>([1]))
        .violations()
        .map((v) => v.message),
    ).toEqual(["'1' (Tags, line 3) does not match /^a(, bad)?$/"])
  })

  it.each([
    ['false', false, '`false`'],
    ['true', true, '`true`'],
    ['null', null, '`null`'],
    ['undefined', undefined, 'nothing (`undefined`)'],
    ['a text', 'a', 'the text "a"'],
    ['a number', 1, 'the number 1'],
    ['an object', { a: 1 }, 'an object'],
  ])('%s refuses the rule', (_, answer, shown) => {
    const rule = tags(answering<Split>(answer))
    const refusal = `(value-not-data): \`split\` of the field Tags answered ${shown} for the value "a, bad" at line 3. It answers a list of texts, the values the one value holds. An answer of another kind is not read as the value unsplit, since its parts would not be judged: correct the function.`
    expect(() => rule.violations()).toThrow(refusal)
    expect(() => rule.check()).toThrow(refusal)
  })
})
