# Bug 0696: eess-md 1.0.0 does not say a predicate's `test()` reads only what a selection handed out

## Status

- **State:** Fixed — 2026-12-14, on `bugs/after-1.0.1`: the refusal says what to write instead, and the
  migration page and `Predicate.test()`'s doc say which elements `test()` reads.
- **Severity:** Medium — fails closed (the call is refused by name, never answered wrongly), but it
  contradicts two stated claims: the refusal names nothing to write instead, which [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5 and
  the 1.0 migration page both promise, and the migration page's "Not changed" covers `test()` by naming
  nothing of it.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14), reporting 11 of its
  tests broken (as reported, not measured here); verified against this repository's build and re-sourced
  to its own example before filing.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

A predicate eess-md exports (`sectionsNamed(…)`, `sectionsAtDepth(…)`, and a combination of them) has
`test(element)`, which the kernel's `Predicate<T>` types for any element
(`packages/core/src/predicate.ts:23`). On 1.0.0, asked of an element of a document's own lists
(`doc.sections`, `doc.links`, …), it throws an `ArchConfigError` (constructed as `NativeRefusal`):

```text
eess-native declined rule "sectionsNamed()" (rule-kind-not-ported): sectionsNamed() asked of an element
no select() of eess-md handed out: the engine judges it in a rule's plan
No JavaScript engine answers in its place.
```

On 0.19.0 the same call answers (`false`, `true` for the two sections of the reproduction). The cases
measured here where `test()` does answer on 1.0.0 are an element a `select()` returned and a document
`corpus().documents()` returned; it also refuses some elements a selection did return (one whose
selection holds another just like it, `packages/md/src/native-collect.ts:969`, and a predicate not built
natively, such as `resideInFile()`), so no one form is a remedy for every case.

What the release says:

- The changelog entry that announced the native engine opens `**Breaking (@nielspeter/eess-md):**` and
  says "Verdicts, findings and reports are the same as before" (`packages/md/CHANGELOG.md:61`); its
  bullets say how often and in what order the caller's own functions are called is not promised
  (`packages/md/CHANGELOG.md:68`), not that `test()` stops answering on such elements.
- The migration page says "A rule kind, option or view method the engine does not judge is refused by
  name, with what to write instead" (`docs/migrating-to-1.0.md:46`), and "Every finding, verdict and
  exit code this page does not name is 0.22's" (`docs/migrating-to-1.0.md:1103`); it names nothing of
  `test()`.

The reason's code, `rule-kind-not-ported`, is
[ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's
reason "a rule kind or option the engine does not judge"; no record plans to judge this call.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs`:

```js
import { corpusFromText, sections, sectionsNamed } from './packages/md/dist/index.js'
const c = corpusFromText({ 'a.md': '# A\n\n## Received\n\ntext\n' })
const named = sectionsNamed('Received')
const doc = c.documents()[0]
try {
  console.log(
    'doc.sections:',
    doc.sections.map((s) => named.test(s)),
  ) // [ false, true ] on 0.19.0
} catch (e) {
  console.log('doc.sections:', e.message) // refused on 1.0.0
}
const picked = sections(c).select({
  label: 'section',
  identify: (s) => ({ name: s.name, file: s.doc.file, line: s.line }),
})
console.log(
  'selected:',
  picked.elements.map((s) => named.test(s)),
) // [ false, true ]
```

## Root cause

Two defects. Since the native cutover a predicate is judged in a rule's plan, and a direct `test()` is
answered by asking a selection again with the predicate added (`packages/md/src/native-collect.ts:948`,
`testOfSelected`; lab finding 5206). An element no selection handed out has no selection to ask, so it
is refused by name (`packages/md/src/native-collect.ts:967`). That much is [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5. But the
clause also requires that "each refusal also says what to do instead", and this one says only "the
engine judges it in a rule's plan": the refusal falls short of the clause, as
[bug 0617](../0617-a-select-refusal-names-no-remedy-its-caller-can-take.md) found for `select()`'s. And the
release's documents say nothing of it: the changelog's break and the migration page name neither the
refusal nor what to write.

## Fix

Both refusals name what to write instead (`testOfSelected`, `packages/md/src/native-collect.ts`): an
element no `select()` handed out is told to put the predicate in the rule
(`sections(c).that().satisfy(p)`, or the builder of the elements meant) or to ask `test()` of a selected
element; an element whose selection holds another just like it is told to put the predicate in the rule.
The migration page gains "A predicate's `test()` answers only elements eess-md can name"
(`docs/migrating-to-1.0.md`), and `Predicate.test()`'s doc says which elements a dialect whose engine
judges its predicates answers (`packages/core/src/predicate.ts`). Answering `test()` on an element of a
document's own lists stays proposal input.

**After review** (2026-12-14). The first remedy named `sections(c)` for every predicate, and a builder
that does not judge a predicate refuses it again (`resideInFolder` on sections, measured): the refusal
now names the shape, a rule over the elements meant on a builder that judges the predicate
(`<builder>(c).that().satisfy(p)`, such as `sections(c)` for a section). The migration page named a
`doc.links` that does not exist; it names `doc.tables` and `doc.codeBlocks`. The kernel's `Predicate.test()`
doc no longer names eess-md.

## Verification

- [x] The remedy, run: `packages/md/tests/test-refusal-names-a-remedy.test.ts` selects the section
      the refused call asked about with `sections(c).that().satisfy(sectionsNamed('Received'))`.
- [x] Red first, through `@nielspeter/eess-md`'s entry: `packages/md/tests/test-refusal-names-a-remedy.test.ts`
      (both refusals name what to write; red against the old texts, run on this branch).
- [x] The migration page's section, and its code fences, checked by `check:corpus` and `check:docs-code`.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
