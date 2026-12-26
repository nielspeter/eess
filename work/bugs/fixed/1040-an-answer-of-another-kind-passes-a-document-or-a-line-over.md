# Bug 1040: an answer of another kind passes a document or a line over in eess-crossvalidate

## Status

- **State:** Fixed — 2026-12-26, on `fix-crossvalidate-wrong-kind-answer`: `entity` of `tableErAgree` and
  `extract` of `scenarioCitationsResolve` answer a value of the kind their place takes, or the call is
  refused by name.
- **Severity:** High — **false green**, and one the engine before 1.0 did not have: a finding is gone and the
  call passes. Reached from a rule file in JavaScript, and from TypeScript where the answer's type is not
  checked: a value typed `any` (`JSON.parse`, an untyped import), or `null` where `strictNullChecks` is off.
- **Origin:** self-found · while building the Python side of eess-crossvalidate on the `eess-py` branch.
- **Also recorded:** the same defect is recorded on the `eess-py` branch under that branch's number 1030, to be closed there by
  this fix when `main` is taken in.
- **Reported:** 2026-12-26 · **Fixed:** 2026-12-26

## Symptom

A function the caller wrote is asked once for each document, or for each line. Where it answered a value of
another kind than the option's type says, eess-crossvalidate 1.0.5 read the answer as "none": the document
was passed over, or the line cited nothing, and the call was green.

Measured through the built packages, 1.0.5 on `main` (615a9339) and stock eess 8595143, both run. Over
`packages/crossvalidate/tests/fixtures/table-er`, the documents `bad-extra-attribute.md` (its diagram draws
`phantomField`, which its table lacks) and `good-entity.md`; `entity` answers the value below for the first
and the heading's name for the second.

| `entity` answers for the document | 1.0.5                                  | stock 8595143                                          |
| --------------------------------- | -------------------------------------- | ------------------------------------------------------ |
| `'JobSchedule'`                   | 1 finding, examined 2                  | the same                                               |
| `undefined`                       | no finding, examined 1                 | the same: the option says so                           |
| `null`                            | **no finding, examined 1**             | `erDiagram does not declare entity 'null'`, examined 2 |
| `5`, `true`                       | **no finding, examined 1**             | `… entity '5'`, `… entity 'true'`, examined 2          |
| `['JobSchedule']`                 | **no finding, examined 1**             | `… entity 'JobSchedule'` (no entity is a list)         |
| `{ name: 'JobSchedule' }`         | **no finding, examined 1**             | `… entity '[object Object]'`, examined 2               |
| `''`                              | `… does not declare entity ''`         | the same                                               |
| no function at all (`entity: 5`)  | refused, `was not given an … function` | `TypeError: options.entity is not a function`          |

`tableErStats` counted one document for each bold row, where stock counted two.

Over `packages/crossvalidate/tests/fixtures/gherkin-citations`, the documents `docs/bad-missing-feature.md`
(it cites `customer-sync.feature`, which is not there) and `docs/good.md`; `extract` answers the value below
for the line with that citation and eess's own reading for every other line.

| `extract` answers for the line                   | 1.0.5                      | stock 8595143                                                                 |
| ------------------------------------------------ | -------------------------- | ----------------------------------------------------------------------------- |
| the citation                                     | 1 finding, examined 4      | the same                                                                      |
| `[]`                                             | no finding, examined 3     | the same                                                                      |
| `null`, `undefined`, `5`, `true`, `{ path }`     | **no finding, examined 3** | `TypeError: extract is not a function or its return value is not iterable`    |
| `'customer-sync.feature'`                        | **no finding, examined 3** | `TypeError: Cannot read properties of undefined (reading 'slice')`            |
| `[['customer-sync.feature']]`, `[{}]`, `[null]`  | **no finding, examined 3** | the same `TypeError`                                                          |
| `[{ path: 5 }]`                                  | **no finding, examined 3** | `TypeError: wanted.lastIndexOf is not a function`                             |
| `[{ path, title: 5 }]`, a `title` that is `null` | **no finding, examined 4** | `cites '5' in … — no such scenario in that feature file`, `cites 'null' in …` |
| a `Set` or a generator of the citation           | **no finding, examined 3** | 1 finding, examined 4: stock iterates what it is given                        |
| `''`                                             | no finding, examined 3     | the same: a text is iterated, and an empty one holds nothing                  |
| no function at all: `extract: 5`, `'x'`, `{}`    | **read as the default**    | `TypeError: extract is not a function …`                                      |
| no function at all: `extract: null`, `undefined` | read as the default        | the same (`options.extract ?? defaultExtract`)                                |

The row of `title: 5` is measured with a path that resolves (`features/job-management.feature`): 1.0.5 read
the citation as one of the whole file, and no longer looked for a scenario.

`scenarioCitationStats` counted one citation fewer for each bold row. Stock threw for an answer it could not
iterate and counted the rest.

### Who can write these

Asked of `tsc` 5.9 with the options' own types:

| answer                                                             | `strict` | `strictNullChecks` off |
| ------------------------------------------------------------------ | -------- | ---------------------- |
| `entity`: `null`                                                   | error    | compiles               |
| `extract`: `null`, `undefined`, `[{ path, title: null }]`          | error    | compiles               |
| `extract: null` (the option)                                       | error    | compiles               |
| `entity`: `5`, a list; `extract`: a text, `[{ path: 5 }]`, a `Set` | error    | error                  |
| `extract: 5` (the option)                                          | error    | error                  |
| any of them, where the value is typed `any` (`JSON.parse(…)`)      | compiles | compiles               |
| `extract`: `[{ path, title: undefined }]`                          | compiles | compiles               |

A rule file in JavaScript reaches every row.

## Reproduction

`packages/crossvalidate/tests/an-answer-of-another-kind.test.ts`: each row above through `tableErAgree`,
`tableErStats`, `scenarioCitationsResolve` and `scenarioCitationStats`, thrown and with `report: 'return'`.
On `main` 74 of its 80 tests are red; the six green ones pin what stays as it is.

## Root cause

`native/crates/eess-crossvalidate-native/src/call.rs` read what the host answered with `as_str()` and
`as_array()`, and took whatever was no text, or no list, for "none": `entity`'s answer where `by_document`
is built, and `extract`'s in `line_citations_of`, where a citation whose `path` was no text was dropped by
a `filter_map` and a `title` that was no text became no title. An `extract` option that named no function
of the caller's was read by `host_id` as the option left out.

The host could not have said more: `answerHost` (`packages/crossvalidate/src/native/glue.ts`) sent
`undefined` as `null`, and `JSON.stringify` then wrote `null` for `null`, `NaN` and a function alike, and
left out a member that was a function. So the engine could not tell `undefined`, which `entity` may answer,
from `null`, which it may not.

## Fix

- **The engine decides, since it knows what each place takes** (`entity_answered`, `citations_answered` in
  `call.rs`). `entity` answers a text, or `undefined` to pass the document over. `extract` answers a list of
  records, each with a `path` that is a text and a `title` that is a text or is not there; an empty list is a
  line that cites nothing. Any other answer refuses the call, and the refusal names the function, what it
  answered, the document or the line it was asked of, and what it answers:

  ```
  eess-native declined rule "tableErAgree()" (value-not-data): tableErAgree()'s `entity` answered null for the document bad-extra-attribute.md. It answers a text, the name of the entity the document describes, or `undefined` to pass the document over. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function.
  ```

- **By a reason that was there.** `value-not-data`, "a value in the plan that is not data" in the closed list
  of [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5:
  the reason this crate already refuses a function with no host by. No reason was added. The `eess-py`
  branch has a reason of its own for an author's function that answers no data; when that branch is merged,
  these two refusals take it.
- **At every door.** The four functions read the answers through the same code, so `tableErAgree` and
  `scenarioCitationsResolve` throw the refusal whether they report or hand their findings back, and
  `tableErStats` and `scenarioCitationStats` throw it too. No receipt is made.
- **The host says what the function answered** (`written` in `glue.ts`). `undefined` is still `null`. A value
  JSON would write as `null`, leave out or refuse is named, with the names eess-md's call back uses:
  `{ $null }`, `{ $number }` for `NaN` and the infinities, `{ $bigint }`, `{ $opaque }` for a function or a
  symbol. A record's member that is `undefined` is left out, which is how stock's spread of the record reads
  it. Nothing deeper than a list of records and their members is written, which also ends a value that holds
  itself.
- **An `extract` that is no function is refused** (`rule-kind-not-ported`, as `entity` already was), with
  what it is. `null` and `undefined` are the option left out, as stock's `??` reads them.

### What was decided, form by form

Stock is the measure of what "none" means; where stock itself did not fail, the option's type is.

| answer                                              | stock              | now              | why                                                                                                   |
| --------------------------------------------------- | ------------------ | ---------------- | ----------------------------------------------------------------------------------------------------- |
| `entity`: `undefined`                               | passed over        | passed over      | the option's own words                                                                                |
| `entity`: `null`                                    | a finding          | refused          | not "none" in stock, nor in the type (`string \| undefined`)                                          |
| `entity`: a number, a list, an object, a function   | a finding          | refused          | stock's finding named `'[object Object]'`: a refusal says what is wrong                               |
| `entity`: `''`                                      | a finding          | the same finding | a text                                                                                                |
| `extract`: `[]`, `[{ path, title: undefined }]`     | read               | read             | the type                                                                                              |
| `extract`: no list, or a citation that is no record | `TypeError`        | refused          | both fail the call; the refusal names the line                                                        |
| `extract`: a `title` that is no text                | looked for as text | refused          | the type; read as text it names a scenario no file has                                                |
| `extract`: `''`                                     | **no citation**    | **refused**      | on purpose: a text is no list, and "an empty text" as none would be the one kind read by its content  |
| `extract`: a `Set`, a generator                     | **iterated**       | **refused**      | on purpose: the type is an array; 1.0.5 read them as no citation, so no caller of 1.0 loses a reading |
| `extract: null` (the option)                        | the default        | the default      | stock's `??`                                                                                          |
| `extract: 5`, `'x'`, `{}`, `false` (the option)     | `TypeError`        | refused          | both fail the call                                                                                    |

Two rows differ from stock on purpose and can turn a call that stock passed into a refusal: `extract`
answering `''`, and `extract` answering an iterable that is no array. Under 1.0.5 both already read as no
citation, so the first is a caller who was green and is now refused; the changeset says so.

For `entity`, a refusal stands where stock made a finding. Both fail the run. The finding is not
reproduced because its text came from JavaScript's writing of the value (`'[object Object]'`,
`'JobSchedule'` for a list of one), which names a cause the caller does not have.

No recorded case holds a function that answers another kind: the recorded calls of these four functions
know a caller's function only by its exact text (`KNOWN_FUNCTIONS` in
`native/crates/eess-crossvalidate-native/tests/function_cases.rs`). So no recorded answer changes, and no
decided answer is written.

## Verification

- [x] Red test written first, through the public functions:
      `packages/crossvalidate/tests/an-answer-of-another-kind.test.ts`, 74 of 80 red on `main`, 80 green now.
- [x] The engine's own tests, in `call.rs`: `an_entity_of_another_kind_refuses_the_call`,
      `an_extract_of_another_kind_refuses_the_call`, `an_extract_that_is_no_function_refuses_the_call`,
      `a_long_line_is_named_by_its_start`.
- [x] What stays: `undefined` passes a document over, `[]` cites nothing, a `title` that is `undefined` is a
      citation of the file, `extract: null` is the default. Each has a test.
- [x] The package's other tests are unchanged and green.
- [ ] deferred→[bug 1041](../1041-gherkin-ts-reads-an-answer-of-another-kind-as-none.md): the same reading
      in the three functions of gherkin↔ts (`extract`, `include`, `isExempt`), measured there. It needs a
      decision this fix does not: stock read `include` and `isExempt` by truthiness.
- [ ] dropped-on-purpose: a planted-fault row. This crate has no matrix of them on `main`; the proof that
      the tests can fail is that they were red on the engine before the fix.

Deferred: [bug 1041](../1041-gherkin-ts-reads-an-answer-of-another-kind-as-none.md)
