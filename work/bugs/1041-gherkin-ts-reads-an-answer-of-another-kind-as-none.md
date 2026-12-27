# Bug 1041: gherkin↔ts reads an answer of another kind as none, or as false

## Status

- **State:** Draft — measured 2026-12-26 on `main` (615a9339) and on stock eess 8595143, both run; no red
  test, not fixed.
- **Severity:** High — **false green**: a scenario leaves `scenariosCovered`, and a citing test leaves
  `scenarioTestsResolve`, and the call reports fewer findings or none. Reached as
  [bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) is: from a rule file
  in JavaScript, and from TypeScript where the answer is typed `any`. The row of `include` is the likely one:
  a JavaScript predicate that answers a truthy value (`(s) => s.tags.length`) was read as stock read it until
  1.0.
- **Origin:** self-found · measuring [bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md),
  whose fix covers md↔mermaid-er's `entity` and md↔gherkin's `extract` only. The same file, another decision.
- **Reported:** 2026-12-26

## Symptom

Over `packages/crossvalidate/tests/fixtures/gherkin-ts`, each call with `report: 'return'`.

`scenarioTestsResolve(project('red'), set, { extract })`, where `extract` answers the value below for the
test title that cites `ghost.feature` and eess's own reading for the others:

| `extract` answers for the title                 | 1.0.5                      | stock 8595143                                                      |
| ----------------------------------------------- | -------------------------- | ------------------------------------------------------------------ |
| eess's own reading                              | 3 findings, examined 3     | the same                                                           |
| `undefined`                                     | 2 findings, examined 2     | the same: the title cites nothing                                  |
| `null`                                          | **2 findings, examined 2** | `TypeError: Cannot read properties of null (reading 'path')`       |
| `5`, `true`, `'text'`, `['ghost.feature', 'x']` | **2 findings, examined 2** | `TypeError: Cannot read properties of undefined (reading 'slice')` |
| `{ path: 5, title: 'x' }`                       | **2 findings, examined 2** | `TypeError: wanted.lastIndexOf is not a function`                  |
| `{ path: 'ghost.feature' }` (no title)          | **2 findings, examined 2** | 3 findings, examined 3                                             |
| `{ path: 'ghost.feature', title: 5 }`           | **2 findings, examined 2** | 3 findings, examined 3                                             |
| no function at all: `extract: 5`                | **read as the default**    | `TypeError: extract is not a function`                             |

`scenariosCovered(project('green'), set, { include })`, where `include` answers the value below for the
scenario `A dup scenario`, which no test cites, and `true` for the others:

| `include` answers for the scenario      | 1.0.5                     | stock 8595143                           |
| --------------------------------------- | ------------------------- | --------------------------------------- |
| `true`                                  | 2 findings, examined 4    | the same                                |
| `false`, `0`, `''`, `null`, `undefined` | 1 finding, examined 3     | the same: falsy                         |
| `1`, `'yes'`, `{}`, `[]`                | **1 finding, examined 3** | 2 findings, examined 4: truthy          |
| no function at all: `include: 5`        | **read as the default**   | `TypeError: number 5 is not a function` |

`scenarioExemptionsCurrent(project('covered'), set, { isExempt })`, where `isExempt` answers the value below
for a scenario tagged `@wip`, which a test cites, and `false` for the others:

| `isExempt` answers for the scenario | 1.0.5                                              | stock 8595143                   |
| ----------------------------------- | -------------------------------------------------- | ------------------------------- |
| `true`                              | the stale exemption, examined 1                    | the same                        |
| `1`, `'yes'`, `{}`, `[]`            | **the finding of a pass over nothing, examined 0** | the stale exemption, examined 1 |

The bold row is red in 1.0.5 too, by another finding. With `expectEmpty: true` it is green there (no finding,
examined 0), where stock still reports the stale exemption: measured.

### Handed over as 1.0 handed it, and to stay read so

[Bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) names an answer's
values for its own two functions only (`NAMED` in `packages/crossvalidate/src/native/glue.ts`); these three
are still handed `undefined` as `null` and the rest as `JSON.stringify` writes it. Its first two writings
named them here too and lost the rows below, which two reviews found and
`packages/crossvalidate/tests/an-answer-of-another-kind.test.ts` now holds. **A fix of this record adds its
three functions to `NAMED` when their readers in `call.rs` decide the kind**, and keeps these rows:

| answer of `include`, `isExempt` or gherkin↔ts's `extract`                                          | stock                             | 1.0.5 and now                                    |
| -------------------------------------------------------------------------------------------------- | --------------------------------- | ------------------------------------------------ |
| `new Boolean(true)`, of this realm or another; an object or a function whose `toJSON` gives `true` | truthy                            | as `true`                                        |
| a record whose `title` is a `String` object, of this realm or another                              | the citation                      | the citation                                     |
| an object or a function whose `toJSON` gives the record                                            | `TypeError`                       | the citation                                     |
| a record with a `then` member                                                                      | the citation                      | the citation                                     |
| a bigint, a `BigInt` object                                                                        | truthy; `TypeError` for `extract` | throws ("Do not know how to serialize a BigInt") |
| an object that holds itself                                                                        | truthy                            | throws ("Converting circular structure")         |

## Reproduction

The calls above. The script that made the tables is not kept; each row is one call.

## Root cause

`native/crates/eess-crossvalidate-native/src/call.rs`: `extract_of` reads a title's citation with
`(value["path"].as_str(), value["title"].as_str())` and takes anything else for no citation; `scenarios_of`
keeps a scenario only where the answer is the boolean `true` (`v.as_bool() == Some(true)`), where stock
filtered by truthiness; `host_id` reads an option that names no function of the caller's as the option left
out.

## Fix

Not built. Two decisions, which [bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md)
did not need:

- **`include` and `isExempt`: truthiness, or a boolean only.** Stock read them by truthiness, so a JavaScript
  predicate that answers a count or a text was right until 1.0. To read them so, the host has to say whether
  the answer is truthy, since JSON holds no function and no symbol (both truthy): eess-md's call back asks
  its host that way (`"read": "two"`). To refuse what is no boolean instead is a break for those callers.
- **`extract`: a record with a `path` and a `title`, both texts, or `undefined`.** As
  [bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md) reads md↔gherkin's:
  the engine refuses another kind by name (`another_kind` in `call.rs`), and the host says what was
  answered once the function is in `NAMED` (`written` in `packages/crossvalidate/src/native/glue.ts`). A record with no `title` made a
  finding in stock only where its path did not resolve.

## Verification

- [ ] Red test written first, through the three functions and `citedScenarioSites`, each row above.
- [ ] `npm run validate` green.

Deferred: none
