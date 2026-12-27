# Bug 1030: An answer of another kind passes a document or a line over, from TypeScript

## Status

- **State:** Fixed — 2026-12-27, by [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md), which is
  this defect recorded and fixed on `main` (pull request 458, released in 1.0.6) and taken into the branch `eess-py` with
  `main`. Nothing was built for this record: it is closed as the same defect under the branch's own number, as that record
  says. What that fix decided otherwise than this record asked is said under Verification.
- **Severity:** High. A false pass: a finding is gone and the call is green. From a rule file in JavaScript, or in TypeScript where the answer's type is not checked (`null` for `undefined` among them, where `strictNullChecks` is off). From Python the call is refused by name since task 120 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Origin:** self-found · building task 120 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-26

## Symptom

Over `packages/crossvalidate/tests/fixtures/authors-functions`, whose `docs/job.md` draws an attribute its table lacks and whose
`docs/user.md` cites a feature file that is not there:

```js
tableErAgree(docs, { table, entity: fromHeading, report: 'return' })
// examined 2: "erDiagram attribute 'phantomField' of 'JobSchedule' is not a row of the property table"
tableErAgree(docs, {
  table,
  entity: (d) => (d.relPath === 'docs/job.md' ? null : fromHeading(d)),
  report: 'return',
})
// examined 1, no finding. The same for 5, ['JobSchedule'] and { name: 'JobSchedule' }.

scenarioCitationsResolve(docs, specs, { extract: stories, report: 'return' })
// examined 3: two findings, one of them "cites `specs/gone.feature` — no such feature file in the set"
scenarioCitationsResolve(docs, specs, {
  extract: (l) => (l.includes('gone') ? null : stories(l)),
  report: 'return',
})
// examined 2, that finding gone. The same for undefined, a text, one citation that is no list, [['…']] and [{ path: 5 }].
```

The calls above are green at `report: 'throw'` and `'warn'` as well (measured by the review of pull request 456).

An `extract` that is no function at all is read as the option left out: the call is judged by the citations of eess's own form,
and says nothing of it. Measured: `extract: 5` and `extract: 'stories'` from TypeScript, and from Python, until task 120, one
that a function of eess-md's made (`extract=longest_of(["a"])`), each found what the call finds without the option.

eess before the native engine (8595143), by its source and not run here, reports `erDiagram does not declare entity 'null'` for
the first (`if (entityName === undefined) continue`), and throws a `TypeError` for the second (`for (const cite of extract(line))`).

## Root cause

`native/crates/eess-crossvalidate-native/src/call.rs` reads what the host answered with `as_str()` and `as_array()`, and takes
whatever is no text, or no list, for "none": `entity`'s value where `by_document` is built, `extract`'s in `line_citations_of`
(a citation whose `path` is no text is dropped by `filter_map`), and the test title's citation in `extract_of`. `scenarios_of`
reads anything but `true` as `false` (read in the code, not measured: `include` and `isExempt` bind a TypeScript project).

## Fix

Built on `main` as [bug 1040](./1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md): the engine refuses the call
by name (`value-not-data`) where a function's answer is none its place takes (`entity_answered`, `citations_answered` in
`native/crates/eess-crossvalidate-native/src/call.rs`), and an `extract` that is no function of the caller's is refused where it
was read as the option left out. Python's host still holds the first two itself (`_PLACES`,
`packages/crossvalidate/python/src/eess_crossvalidate/_runtime.py`).

## Verification

- [x] Each call above throws from TypeScript, naming the function and what it answered, and none returns a receipt:
      `packages/crossvalidate/tests/an-answer-of-another-kind.test.ts`, which came with `main`. **One row was decided
      otherwise:** `entity` answering `null` is none, as `undefined` is, and passes the document over on purpose (that record,
      "What was decided").
- [ ] dropped-on-purpose — `packages/crossvalidate/python/tests/test_crossvalidate_functions.py` green with `_PLACES` taken
      out: not done, and not owed by this defect. The host's check stays: it refuses before the engine is asked, in Python's
      words and by the names Python's tests hold (`author-function-answered-no-data`), and the engine's refusal now stands
      behind it where it stood alone before. Taking it out is a change to eess-crossvalidate's Python runtime with no wrong
      answer behind it.

Deferred: none
