# Bug 0696: eess-md 1.0.0 does not say a predicate's `test()` reads only what a selection handed out

## Status

- **State:** Draft — reproduced 2026-12-14 on `main` at a99a07e7 through the public eess-md entry; no red
  test yet. Record only.
- **Severity:** Medium — fails closed (the call is refused by name, never answered wrongly), but an
  adopter's tests that called a predicate's `test()` directly broke on upgrading to 1.0.0 with nothing
  in the changelog to say why: 11 of one adopter's tests.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14); verified against
  this repository's build and re-sourced to its own example before filing.
- **Reported:** 2026-12-14

## Symptom

A predicate eess-md exports (`sectionsNamed(…)`, `sectionsAtDepth(…)`, and any combination of them)
has `test(element)`, which the kernel's `Predicate<T>` types for any element
(`packages/core/src/predicate.ts:23`). On 1.0.0 it answers only for an element something of eess-md
handed out: one a `select()` returned, or a document `corpus().documents()` returned. Asked of an
element of a document's own lists (`doc.sections`, `doc.links`, …), it throws:

```text
NativeRefusal: eess-native declined rule "sectionsNamed()" (rule-kind-not-ported): sectionsNamed() asked
of an element no select() of eess-md handed out: the engine judges it in a rule's plan
```

On 0.19.0 the same call answered `true` or `false`. eess-md's 1.0.0 changelog
(`packages/md/CHANGELOG.md:68`) says only that how often and in what order the caller's own functions
are called is not promised. It does not say that `test()` stops answering on such elements, nor what to
write instead. The reason's code, `rule-kind-not-ported`, reads as a port to come; it is
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's
reason "a rule kind or option the engine does not judge", and no record plans to judge this call.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs`:

```js
import { corpusFromText, sections, sectionsNamed } from './packages/md/dist/index.js'
const c = corpusFromText({ 'a.md': '# A\n\n## Received\n\ntext\n' })
const named = sectionsNamed('Received')
const doc = c.documents()[0]
try {
  named.test(doc.sections[1])
} catch (e) {
  console.log('doc.sections:', e.message) // refused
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

Not a defect of the engine: since the native cutover a predicate is judged in a rule's plan, and a
direct `test()` is answered by asking a selection again with the predicate added
(`packages/md/src/native-collect.ts:948`, `testOfSelected`; finding 5206). An element no selection handed
out has no selection to ask, so it is refused by name (`packages/md/src/native-collect.ts:967`), as
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5 requires. The defect is the documentation: the changelog entry that announced the
native engine, and the `Predicate<T>` type's doc, say nothing of it, so the break was unmarked.

## Fix

Not designed. Candidates: say it where an adopter reads it, the changelog's next release and the
`test()` doc on `Predicate<T>`, with the form to write instead (`sections(c).that().satisfy(predicate)
.select(…)`, or `test()` on an element a `select()` returned); and make the refusal's text say that
form rather than "the engine judges it in a rule's plan" ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 3). Answering `test()` on an
element of a document's own lists would be a new capability: proposal input, not this bug.

## Verification

- [ ] Red first: a test that reads the refusal's text for an element of `doc.sections` and requires it to
      name the form to write instead.
- [ ] The changelog of the next eess-md release and the `test()` doc say which elements `test()` reads.
- [ ] `npm run validate` green.

Deferred: none
