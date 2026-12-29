import { describe, it, expect } from 'vitest'
import { formatViolationsJson, type Selection, ArchRuleError } from '../src/index.js'
import { correspondence } from '../src/index.js'

interface Named {
  name: string
}
const idName = (x: Named): { name: string } => ({ name: x.name })
const sel = <T>(
  elements: T[],
  label: string,
  identify: (el: T) => { name: string },
): Selection<T> => ({
  elements,
  label,
  identify,
})

describe('correspondence()', () => {
  // Bugs 0122 and 0113: `TerminalBuilder` subclasses build violations directly,
  // with no `ConditionContext` to carry the rule's own metadata. Before the
  // stamp in `applyFilters`, `.violations()` returned them bare — so the
  // caller-owns-emission path (ADR-008) lost the rationale in every format, and
  // `.rule({ suggestion })` on a two-sided rule could never render a `Fix:` line.
  it('carries because, suggestion, docs and ruleId onto EVERY violation from .violations()', () => {
    // Two ghosts, asserted by identity rather than by count: stamping only
    // `result[0]` survives a single-violation test, and every correspondence in
    // this repo happens to emit one violation per fixture, so nothing else here
    // could have caught it.
    const left = sel([{ name: 'A' }, { name: 'GHOST-1' }, { name: 'GHOST-2' }], 'index row', idName)
    const right = sel([{ name: 'A' }], 'file', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .because('an index row that names no file is a spec pointing at nothing')
      .rule({ id: 'spec/index-matches-files', suggestion: 'remove the row', docs: 'adr/001.md' })
      .violations()

    expect(v.map((x) => [x.element, x.ruleId, x.because, x.suggestion, x.docs])).toEqual([
      [
        'GHOST-1',
        'spec/index-matches-files',
        'an index row that names no file is a spec pointing at nothing',
        'remove the row',
        'adr/001.md',
      ],
      [
        'GHOST-2',
        'spec/index-matches-files',
        'an index row that names no file is a spec pointing at nothing',
        'remove the row',
        'adr/001.md',
      ],
    ])
  })

  it('carries the rationale into --format json, which returned null before', () => {
    const left = sel([{ name: 'GHOST' }], 'index row', idName)
    const right = sel<Named>([], 'file', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .because('the rationale')
      .rule({ id: 'r', suggestion: 'the remedy' })
      .violations()

    const parsed: unknown = JSON.parse(formatViolationsJson(v))
    expect(parsed).toMatchObject({
      violations: [{ ruleId: 'r', because: 'the rationale', suggestion: 'the remedy' }],
    })
  })

  it('stamps because without .rule() — .because() alone is enough', () => {
    const left = sel([{ name: 'GHOST' }], 'index row', idName)
    const right = sel<Named>([], 'file', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .because('the rationale')
      .violations()

    expect(v[0]?.because).toBe('the rationale')
    expect(v[0]?.ruleId).toBeUndefined()
  })

  // Named for what it pins, after review measured that its previous name — "does
  // not overwrite metadata a violation already carries" — described a property it
  // could not test (the rule sets no `suggestion`, so nothing is stamped and the
  // assertion is vacuous). The real non-overwrite guard is exercised directly
  // against `applyFilters` in execute-rule.test.ts. What this DOES pin is worth
  // keeping: the two remedy routes occupy different places and do not merge.
  it('suggest folds into the message and never becomes v.suggestion', () => {
    const left = sel([{ name: 'GHOST' }], 'index row', idName)
    const right = sel<Named>([], 'file', idName)
    const v = correspondence({
      left,
      right,
      keyBy: (e: Named) => e.name,
      suggest: { left: (info) => `drop the row for ${info.name}` },
    })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .because('why')
      .rule({ id: 'r' })
      .violations()

    expect(v[0]?.message).toContain('drop the row for GHOST')
    expect(v[0]?.suggestion).toBeUndefined()
  })

  // Pins a known limitation rather than a desired behaviour (bug 0124). A
  // rule-level `suggestion` is stamped onto every branch, so on a two-directional
  // rule the same remedy is shown for opposite causes: "no matching file" wants
  // the row removed, "no matching row" wants one added. Documented in the
  // changeset; per-side `suggest` is the correct tool when the remedy differs.
  // This test exists so the day it is fixed, it fails and says why.
  it('stamps one rule-level suggestion onto every branch, including opposite ones', () => {
    const left = sel([{ name: 'ONLY-LEFT' }], 'index row', idName)
    const right = sel([{ name: 'ONLY-RIGHT' }], 'file', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'both' })
      .rule({ id: 'r', suggestion: 'remove the row from the index' })
      .violations()

    expect(v.map((x) => [x.element, x.suggestion])).toEqual([
      ['ONLY-LEFT', 'remove the row from the index'],
      // ← the remedy for this one is "add a row", not "remove" it
      ['ONLY-RIGHT', 'remove the row from the index'],
    ])
  })

  it('beComplete passes when both sets match by key', () => {
    const left = sel([{ name: 'A' }, { name: 'B' }], 'diagram class', idName)
    const right = sel([{ name: 'A' }, { name: 'B' }], 'TS class', idName)
    expect(() =>
      correspondence({ left, right, keyBy: (e: Named) => e.name })
        .should()
        .beComplete()
        .check(),
    ).not.toThrow()
  })

  it('flags a left element with no right counterpart', () => {
    const left = sel([{ name: 'A' }, { name: 'Extra' }], 'diagram class', idName)
    const right = sel([{ name: 'A' }], 'TS class', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'both' })
      .violations()
    expect(v).toHaveLength(1)
    expect(v[0]?.message).toMatch(/Extra.*no matching TS class/)
  })

  it('flags a right element with no left counterpart', () => {
    const left = sel([{ name: 'A' }], 'L', idName)
    const right = sel([{ name: 'A' }, { name: 'B' }], 'R', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete()
      .violations()
    expect(v.some((x) => x.message.includes('"B"'))).toBe(true)
  })

  it('direction left-to-right ignores unmatched right elements', () => {
    const left = sel([{ name: 'A' }], 'L', idName)
    const right = sel([{ name: 'A' }, { name: 'B' }], 'R', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .violations()
    expect(v).toHaveLength(0)
  })

  it('detects ambiguous many-to-one matches', () => {
    const left = sel([{ name: 'A' }], 'L', idName)
    const right = sel([{ name: 'A' }, { name: 'A' }], 'R', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete({ direction: 'left-to-right' })
      .violations()
    expect(v.some((x) => /ambiguous/.test(x.message))).toBe(true)
  })

  it('matchBy fallback works when there is no shared key', () => {
    const left = sel([{ name: 'x', n: 1 }], 'L', idName)
    const right = sel([{ name: 'y', m: 1 }], 'R', idName)
    expect(() =>
      correspondence({ left, right, matchBy: (l, r) => l.n === r.m })
        .should()
        .beComplete()
        .check(),
    ).not.toThrow()
  })

  it('preserveRelations flags a relation missing on the counterpart', () => {
    const left = sel([{ name: 'A', deps: ['B'] }], 'L', idName)
    const right = sel([{ name: 'A', imports: [] as string[] }], 'R', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .preserveRelations({ left: (l) => l.deps, right: (r) => r.imports })
      .violations()
    expect(v).toHaveLength(1)
    expect(v[0]?.message).toMatch(/relates to "B"/)
  })

  it('is a TerminalBuilder — because/rule/excluding/warn available', () => {
    const left = sel([{ name: 'Extra' }], 'L', idName)
    const right = sel([], 'R', idName)
    const v = correspondence({ left, right, keyBy: (e: Named) => e.name })
      .should()
      .beComplete()
      .because('diagram must match code')
      .rule({ id: 'crossval/test' })
      .excluding('Extra')
      .expectAllExcluded() // bug 0233: every finding excluded is declared
      .violations()
    expect(v).toHaveLength(0) // excluded
  })

  // --- keyBy shapes (plan 0062) ---

  it('keys by each side identify().name when keyBy is omitted', () => {
    const left = sel([{ name: 'A' }, { name: 'Ghost' }], 'L', idName)
    const right = sel([{ name: 'A' }], 'R', idName)
    const v = correspondence({ left, right }) // no keyBy
      .should()
      .beComplete({ direction: 'both' })
      .violations()
    expect(v).toHaveLength(1)
    expect(v[0]?.element).toBe('Ghost')
  })

  it('accepts a { left, right } pair — each side keyed by its own type, no union code', () => {
    // Two genuinely different element types with different key shapes.
    interface Row {
      cell: string
    }
    interface Pkg {
      pkgName: string
    }
    const left = sel<Row>([{ cell: 'core' }, { cell: 'md' }], 'row', (r) => ({ name: r.cell }))
    const right = sel<Pkg>([{ pkgName: 'core' }], 'pkg', (p) => ({ name: p.pkgName }))
    const v = correspondence({
      left,
      right,
      keyBy: { left: (r) => r.cell, right: (p) => p.pkgName },
    })
      .should()
      .beComplete({ direction: 'both' })
      .violations()
    expect(v).toHaveLength(1)
    expect(v[0]?.element).toBe('md') // in the table, no package
  })

  it('joins on the key even when it differs from the display name', () => {
    // Display "ADR 001" / "ADR 002"; join on the bare number.
    interface Indexed {
      display: string
      num: string
    }
    const left = sel<Indexed>(
      [
        { display: 'ADR 001', num: '001' },
        { display: 'ADR 002', num: '002' },
      ],
      'index row',
      (x) => ({ name: x.display }),
    )
    const right = sel<Indexed>([{ display: 'file 001', num: '001' }], 'file', (x) => ({
      name: x.display,
    }))
    const v = correspondence({
      left,
      right,
      keyBy: { left: (x) => x.num, right: (x) => x.num },
    })
      .should()
      .beComplete({ direction: 'both' })
      .violations()
    expect(v).toHaveLength(1)
    expect(v[0]?.element).toBe('ADR 002') // element uses the display name from identify()
  })

  describe('ADR-010 cardinality exemption — per-check, not blanket (plan 0088 review)', () => {
    it('beComplete() over two empty sides passes — an absence assertion with nothing to be absent', () => {
      const left = sel<Named>([], 'index row', idName)
      const right = sel<Named>([], 'file', idName)
      expect(() => {
        correspondence({ left, right, keyBy: (e: Named) => e.name })
          .should()
          .beComplete()
          .check()
      }).not.toThrow()
    })

    it('preserveRelations() over two empty sides passes too — the exemption is not beComplete()-only', () => {
      const left = sel<Named>([], 'index row', idName)
      const right = sel<Named>([], 'file', idName)
      expect(() => {
        correspondence({ left, right, keyBy: (e: Named) => e.name })
          .should()
          .preserveRelations({ left: () => [], right: () => [] })
          .check()
      }).not.toThrow()
    })

    it('with no check chained at all, two empty sides is NOT exempt — an empty check list asserts nothing', () => {
      // Mirrors RuleBuilder.assertsCardinality()'s own "[].every() is
      // vacuously true" guard: an unconfigured correspondence over an empty
      // project is a dead instrument, not a satisfied absence assertion.
      const left = sel<Named>([], 'index row', idName)
      const right = sel<Named>([], 'file', idName)
      try {
        correspondence({ left, right, keyBy: (e: Named) => e.name }).check()
        expect.unreachable('should have thrown')
      } catch (error) {
        expect(error).toBeInstanceOf(ArchRuleError)
        const archError = error as ArchRuleError
        expect(archError.violations[0]!.message).toMatch(/examined zero units/)
      }
    })
  })

  // Bug 0400: a one-way check reads one side, so only that side is evidence. Counting both let a
  // non-empty unread side hide an empty checked side from `.expectNonEmpty()` and expire
  // `.expectEmpty()` on a side the check never read.
  describe('a one-way check counts only the side it reads (bug 0400)', () => {
    const empty = (): Selection<Named> => sel<Named>([], 'citation', idName)
    const one = (): Selection<Named> => sel<Named>([{ name: 'x' }], 'test title', idName)
    const keyBy = (e: Named): string => e.name

    it('a left-to-right beComplete() over an empty left side reds its expectNonEmpty() declaration', () => {
      const v = correspondence({ left: empty(), right: one(), keyBy })
        .should()
        .beComplete({ direction: 'left-to-right' })
        .expectNonEmpty()
        .violations()
      expect(v.map((x) => x.message)).toEqual([expect.stringMatching(/\.expectNonEmpty\(\)/)])
      expect(v.examined).toBe(0)
    })

    it('a right-to-left beComplete() over an empty right side reds its expectNonEmpty() declaration', () => {
      const v = correspondence({ left: one(), right: empty(), keyBy })
        .should()
        .beComplete({ direction: 'right-to-left' })
        .expectNonEmpty()
        .violations()
      expect(v.map((x) => x.message)).toEqual([expect.stringMatching(/\.expectNonEmpty\(\)/)])
    })

    it('expectEmpty() on a one-way check does not expire because the side it never reads holds something', () => {
      const v = correspondence({ left: empty(), right: one(), keyBy })
        .should()
        .beComplete({ direction: 'left-to-right' })
        .expectEmpty()
        .violations()
      expect(v).toHaveLength(0)
      expect(v.declaredEmpty).toBe(true)
    })

    it('an entry of .excluding() beside expectEmpty() is told as one of a check that reads nothing (bug 1124)', () => {
      const v = correspondence({ left: empty(), right: one(), keyBy })
        .should()
        .beComplete({ direction: 'left-to-right' })
        .excluding('Gone')
        .expectEmpty()
        .violations()
      expect(v.map((x) => x.element)).toEqual(["'Gone'"])
      expect(v[0]?.message).toContain('The rule says by .expectEmpty() that it looks at nothing')
    })

    it('a one-way beComplete() over an empty checked side, declaring nothing, passes as an absence assertion', () => {
      const v = correspondence({ left: empty(), right: one(), keyBy })
        .should()
        .beComplete({ direction: 'left-to-right' })
        .violations()
      expect(v).toHaveLength(0)
      expect(v.examined).toBe(0)
      expect(v.declaredEmpty).toBe(true)
    })

    it('beComplete() in both directions over two empty sides reds its expectNonEmpty() declaration', () => {
      const v = correspondence({ left: empty(), right: empty(), keyBy })
        .should()
        .beComplete()
        .expectNonEmpty()
        .violations()
      expect(v.map((x) => x.message)).toEqual([expect.stringMatching(/\.expectNonEmpty\(\)/)])
    })

    it('beComplete() in both directions still counts both sides', () => {
      const v = correspondence({ left: empty(), right: one(), keyBy })
        .should()
        .beComplete()
        .expectNonEmpty()
        .violations()
      expect(v.map((x) => x.message)).toEqual(['test title "x" has no matching citation'])
      expect(v.examined).toBe(1)
    })

    it('preserveRelations() over two sides that share no key examined nothing, so expectNonEmpty() reds', () => {
      const v = correspondence({
        left: sel<Named>([{ name: 'a' }], 'citation', idName),
        right: one(),
        keyBy,
      })
        .should()
        .preserveRelations({ left: () => ['r'], right: () => [] })
        .expectNonEmpty()
        .violations()
      expect(v.map((x) => x.message)).toEqual([expect.stringMatching(/\.expectNonEmpty\(\)/)])
      expect(v.examined).toBe(0)
    })

    it('with no check chained, non-empty sides examined nothing — nothing was asserted over them', () => {
      const v = correspondence({ left: one(), right: one(), keyBy }).violations()
      expect(v.map((x) => x.message)).toEqual([expect.stringMatching(/examined zero units/)])
    })

    it('preserveRelations() counts each left element it compared', () => {
      const v = correspondence({
        left: sel<Named>([{ name: 'x' }, { name: 'a' }], 'citation', idName),
        right: one(),
        keyBy,
      })
        .should()
        .preserveRelations({ left: () => [], right: () => [] })
        .violations()
      expect(v.examined).toBe(1)
    })
  })
})
