// Bug 0696: a predicate's test() asked of an element eess-md cannot name is refused, and the refusal
// says what to write instead (ADR-025 clause 5, ADR-009 rule 3).
import { describe, expect, it } from 'vitest'
import { corpusFromText, links, resideInFolder, sections, sectionsNamed } from '../src/index.js'
import type { MdLink } from '../src/index.js'

/** What `f` throws, as its message. */
const refusal = (f: () => unknown): string => {
  try {
    f()
    return 'no throw'
  } catch (e) {
    return String(Reflect.get(Object(e), 'message'))
  }
}

describe("test()'s refusal names what to write instead (bug 0696)", () => {
  it("an element of a document's own lists: put the predicate in the rule", () => {
    const c = corpusFromText({ 'a.md': '# A\n\n## Received\n\ntext\n' })
    const [section] = c.documents()[0]?.sections ?? []
    if (section === undefined) throw new Error('no section')
    // A document's own section is not the element type `test()` takes; a caller writing JavaScript
    // hands it all the same, so the call is made as theirs is, without the type.
    const named = sectionsNamed('Received')
    const test: unknown = Reflect.get(named, 'test')
    const ask = (): unknown => {
      const answer: unknown =
        typeof test === 'function' ? Reflect.apply(test, named, [section]) : undefined
      return answer
    }
    expect(refusal(ask)).toContain(
      'Put it in a rule over the elements you mean, on a builder that judges it (`<builder>(c).that().satisfy(sectionsNamed(…))`, such as `sections(c)` for a section)',
    )
    // The remedy, run: the rule over sections selects the section asked about.
    const picked = sections(c)
      .that()
      .satisfy(named)
      .select({ label: 's', identify: (s) => ({ name: s.name }) })
      .elements.map((s) => s.name)
    expect(picked).toEqual(['Received'])
  })

  it('an element its selection holds another just like: put the predicate in the rule', () => {
    const c = corpusFromText({ 'a.md': '# A\n\n[r][ref] [r][ref]\n\n[ref]: b.md\n' })
    const [first] = links(c).select({ label: 'l', identify: (l) => ({ name: l.url }) }).elements
    if (first === undefined) throw new Error('no link')
    const token = resideInFolder('nowhere')
    const ask = (l: MdLink) => (): unknown => {
      const test: unknown = Reflect.get(token, 'test')
      const answer: unknown =
        typeof test === 'function' ? Reflect.apply(test, token, [l]) : undefined
      return answer
    }
    expect(refusal(ask(first))).toMatch(
      /put it in the rule instead \(`\.that\(\)\.satisfy\(resideInFolder\(…\)\)`/,
    )
  })
})
