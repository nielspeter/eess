import { describe, it, expect } from 'vitest'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import { corpus, corpusFromText, pointers } from '../src/index.js'

const fixtureRoot = join(dirname(fileURLToPath(import.meta.url)), 'fixtures/corpus')

describe('pointers()', () => {
  it('resolve() flags broken, stale and ambiguous live pointers, not ok/fenced', () => {
    const c = corpus({ roots: ['docs/pointers.md'], cwd: fixtureRoot })
    const v = pointers(c).that().areLive().should().resolve().violations()
    const messages = v.map((x) => x.message).join('\n')

    // Three classes, each asserted by its own message rather than by a count:
    // a version that emitted three copies of one class would satisfy a bare
    // `toHaveLength(3)`.
    //
    // `dup.ts` moved from the not-flagged list to here in bug 0254 — it used to
    // be skipped silently while still counting toward the caller's denominator.
    expect(v).toHaveLength(3)
    expect(messages).toMatch(/broken code pointer.*missing\.ts/s)
    expect(messages).toMatch(/stale code pointer.*app\.ts.*line 99/s)
    expect(messages).toMatch(/ambiguous code pointer.*dup\.ts/s)

    // Still NOT flagged: ok full path, ok bare basename, fenced. These are the
    // assertions that keep the fix from being "flag everything" — without them
    // a condition that violated on every pointer would pass the three above.
    expect(messages).not.toMatch(/:3\b/) // ok full path
    // Double quotes, not backticks: every message quotes the raw pointer as
    // `"app.ts:2"`. The first version of this line used backticks and therefore
    // could never match, passing whatever the code did — a vacuous assertion in
    // a test about vacuity, found in review.
    expect(messages).not.toMatch(/"app\.ts:2"/) // ok bare basename
    expect(messages).not.toMatch(/:1000/) // fenced → ignored
  })

  it('areLive excludes frozen docs; areFrozen includes only them', () => {
    const c = corpus({
      roots: ['docs/pointers.md', 'docs/completed/old.md'],
      cwd: fixtureRoot,
      frozen: ['**/completed/**'], // nothing is frozen unless named (bug 0497)
    })

    const live = pointers(c).that().areLive().should().resolve().violations()
    expect(live.some((x) => x.message.includes('gone.ts'))).toBe(false) // frozen, excluded

    const frozen = pointers(c).that().areFrozen().should().resolve().violations()
    expect(frozen).toHaveLength(1)
    expect(frozen[0]?.message).toMatch(/gone\.ts/)
  })

  it('a bare basename resolves when unique', () => {
    const c = corpus({ roots: ['docs/pointers.md'], cwd: fixtureRoot })
    const v = pointers(c).that().areLive().should().resolve().violations()
    // `app.ts:2` is a unique bare basename → resolves to src/app.ts, line 2 in range → no violation
    expect(v.some((x) => x.element.includes('app.ts:2'))).toBe(false)
  })
})

// Unique path-suffix resolution (plan 0064): a partial path resolves to the one
// file ending with it — bare basename is just the single-segment case.
describe('pointers() — path-suffix resolution', () => {
  const suffixRoot = join(dirname(fileURLToPath(import.meta.url)), 'fixtures/suffix')
  const c = () => corpus({ roots: ['doc.md'], cwd: suffixRoot })

  it('resolves a unique partial path; the ambiguous and the missing both report', () => {
    const v = pointers(c()).that().areLive().should().resolve().violations()
    // admin/index.vue → app/pages/admin/index.vue (unique suffix) resolves.
    // dup/x.ts → a/dup/x.ts AND b/dup/x.ts → ambiguous, reported (bug 0254).
    // ghost/missing.ts → nothing ends with it → broken.
    //
    // Asserted as a set of classes, so a regression that reported the ambiguous
    // one AS broken — losing the candidate list and the remedy with it — fails
    // here rather than passing on the count.
    expect(v).toHaveLength(2)
    const messages = v.map((x) => x.message)
    expect(messages.filter((m) => /^broken/.test(m))).toHaveLength(1)
    expect(messages.filter((m) => /^ambiguous/.test(m))).toHaveLength(1)
    expect(messages.join('\n')).toMatch(/broken.*ghost\/missing\.ts/s)
  })

  it('an ambiguous suffix is a violation naming every candidate (bug 0254)', () => {
    const v = pointers(c()).that().areLive().should().resolve().violations()
    const ambiguous = v.filter((x) => x.message.includes('ambiguous'))
    expect(ambiguous).toHaveLength(1)

    // The candidates by name, not a count of them: a message saying "2 files"
    // and nothing else leaves the author with the same problem they started
    // with, and would satisfy a bare length assertion.
    expect(ambiguous[0]?.message).toMatch(/a\/dup\/x\.ts/)
    expect(ambiguous[0]?.message).toMatch(/b\/dup\/x\.ts/)
    expect(ambiguous[0]?.message).toMatch(/dup\/x\.ts:2/)
  })

  it('the ambiguous violation carries the remedy, and no autofix', () => {
    const v = pointers(c()).that().areLive().should().resolve().violations()
    const ambiguous = v.find((x) => x.message.includes('ambiguous'))

    // ADR-009: the failure surface is the instruction. The remedy rides in the
    // message rather than `because`, because `because` is rule-level and the
    // caller's to set (ADR-008) — one rule covers broken, stale AND ambiguous,
    // which need different remedies. The message is the per-violation field.
    expect(ambiguous?.message).toMatch(/longer suffix/)

    // No autofix: the whole point is that the repair is NOT deterministic.
    // A fix here would rewrite the pointer to whichever candidate sorted first.
    expect(ambiguous?.fix).toBeUndefined()
  })

  it('CONTROL — the unique suffix still resolves, so this is not "flag everything"', () => {
    // Without this, a change that violated on every suffix match would satisfy
    // both tests above. `admin/index.vue` has exactly one candidate.
    const v = pointers(c()).that().areLive().should().resolve().violations()
    expect(v.map((x) => x.message).join('\n')).not.toMatch(/admin\/index\.vue/)
  })

  it('exact mode requires the full path — a shortened-but-unique pointer is broken', () => {
    const v = pointers(c()).that().areLive().should().resolve({ paths: 'exact' }).violations()
    const messages = v.map((x) => x.message).join('\n')
    // Under exact, the unique-suffix pointer no longer resolves.
    expect(messages).toMatch(/broken.*admin\/index\.vue/s)
    // The missing one is still broken.
    expect(messages).toMatch(/broken.*ghost\/missing\.ts/s)
  })
})

describe('pointers() — HTML-comment sanctions (family exclusion mechanism)', () => {
  it('an HTML eess-exclude comment above the line sanctions the pointer for its rule id', () => {
    const c = corpus({ roots: ['docs/sanctioned-pointer.md'], cwd: fixtureRoot })
    const v = pointers(c)
      .that()
      .areLive()
      .should()
      .resolve()
      .rule({ id: 'corpus/pointers-resolve' })
      .violations()
    expect(v).toHaveLength(0)
  })

  it('the sanction is rule-id-scoped: a different id still fails (both forms)', () => {
    const c = corpus({ roots: ['docs/sanctioned-pointer.md'], cwd: fixtureRoot })
    const v = pointers(c)
      .that()
      .areLive()
      .should()
      .resolve()
      .rule({ id: 'corpus/other-rule' })
      .violations()
    // Neither the single-line- nor the block-sanctioned pointer is excluded
    // for a rule id the comments don't name.
    expect(v).toHaveLength(2)
    expect(v.every((x) => /missing\.ts/.test(x.message))).toBe(true)
  })
})

describe('pointers() — a line count reads the lines a file has (bug 0561)', () => {
  // `split('\n').length` counted the empty string after a final newline as a line, so a pointer
  // one past the end of a file ending in a newline passed, and an empty file had one line.
  const c = corpusFromText({
    'docs/p.md': [
      '# P',
      '',
      '- `src/two.ts:2` `src/two.ts:3` `src/two.ts:1-2` `src/two.ts:2-3`',
      '- `src/empty.ts:1`',
      '- `src/bare.ts:2` `src/bare.ts:3`',
      '- `src/crlf.ts:2` `src/crlf.ts:3`',
      '- `src/blank.ts:3` `src/blank.ts:4`',
      '- `src/newline.ts:1` `src/newline.ts:2`',
      '- `src/one.ts:1`',
      '',
    ].join('\n'),
    'src/two.ts': 'a\nb\n',
    'src/empty.ts': '',
    'src/bare.ts': 'a\nb',
    'src/crlf.ts': 'a\r\nb\r\n',
    'src/blank.ts': 'a\nb\n\n',
    'src/newline.ts': '\n',
    'src/one.ts': 'a',
  })
  const messages = (): string[] =>
    pointers(c)
      .should()
      .resolve()
      .violations()
      .map((v) => v.message)

  it('a pointer one past the end of a file ending in a newline is stale, with its real count', () => {
    expect(messages()).toContain(
      'stale code pointer: src/two.ts has 2 lines; "src/two.ts:3" references line 3',
    )
    expect(messages()).toContain(
      'stale code pointer: src/two.ts has 2 lines; "src/two.ts:2-3" references line 3',
    )
  })

  it('a pointer into an empty file is stale: it has no lines', () => {
    expect(messages()).toContain(
      'stale code pointer: src/empty.ts has 0 lines; "src/empty.ts:1" references line 1',
    )
  })

  it('exactly the lines past the end are stale, in every shape a file ends in', () => {
    // One exact list: the last line passes with and without a final newline, in CRLF, before a
    // blank last line, in a file that is one newline (one line) and in a one-character file.
    expect(messages()).toEqual([
      'stale code pointer: src/two.ts has 2 lines; "src/two.ts:3" references line 3',
      'stale code pointer: src/two.ts has 2 lines; "src/two.ts:2-3" references line 3',
      'stale code pointer: src/empty.ts has 0 lines; "src/empty.ts:1" references line 1',
      'stale code pointer: src/bare.ts has 2 lines; "src/bare.ts:3" references line 3',
      'stale code pointer: src/crlf.ts has 2 lines; "src/crlf.ts:3" references line 3',
      'stale code pointer: src/blank.ts has 3 lines; "src/blank.ts:4" references line 4',
      'stale code pointer: src/newline.ts has 1 lines; "src/newline.ts:2" references line 2',
    ])
  })

  it('a pointer one past the end of a file under an external root is stale', () => {
    const external = corpus({
      cwd: join(dirname(fileURLToPath(import.meta.url)), 'fixtures/external-root/repo-line-count'),
      roots: ['docs/**'],
    })
    const legacy = join(dirname(fileURLToPath(import.meta.url)), 'fixtures/external-root/legacy')
    const v = pointers(external)
      .should()
      .resolve({ externalRoots: [legacy] })
      .violations()
    expect(v.map((x) => x.message)).toEqual([
      `stale code pointer: ${legacy}/legacy-src/Thing.groovy has 5 lines; "legacy-src/Thing.groovy:6" references line 6`,
    ])
  })
})
