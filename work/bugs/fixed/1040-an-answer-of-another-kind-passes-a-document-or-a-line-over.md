# Bug 1040: an answer of another kind passes a document or a line over in eess-crossvalidate

## Status

- **State:** Fixed — 2026-12-26, on `fix-crossvalidate-wrong-kind-answer`: `entity` of `tableErAgree` and
  `extract` of `scenarioCitationsResolve` answer a value of the kind their place takes, or the call is
  refused by name. `entity` answering `null` is none, as `undefined` is.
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

**The row of `null` stays as it is, on purpose.** `entity` answering `null` is none, as `undefined` is: see
"What was decided" below. Every other bold row of this table is closed.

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
left out a member that was a function. So the engine could not tell `undefined` from `null`, nor either from
a function.

## Fix

- **The engine decides, since it knows what each place takes** (`entity_answered`, `citations_answered` in
  `call.rs`). `entity` answers a text, or `undefined` or `null` to pass the document over. `extract` answers a
  list of records, each with a `path` that is a text and a `title` that is a text or is not there; an empty
  list is a line that cites nothing. Any other answer refuses the call, and the refusal names the function,
  what it answered, the document or the line it was asked of, and what it answers:

  ```
  eess-native declined rule "tableErAgree()" (value-not-data): tableErAgree()'s `entity` answered the number 5 for the document bad-extra-attribute.md. It answers a text, the name of the entity the document describes, or `undefined` to pass the document over. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function.
  ```

  A line is named by the first document that holds it, its number there and its text
  (`for line 3 of docs/bad-missing-feature.md ("See …")`): `extract` is asked once for a line's text,
  wherever it stands. A promise is named as one, with "the function is not awaited: make it synchronous",
  since an `async` function is the likeliest way to get here.

- **By a reason that was there.** `value-not-data`, "a value in the plan that is not data" in the closed list
  of [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5:
  the reason this crate already refuses a function with no host by. No reason was added. The `eess-py`
  branch has a reason of its own for an author's function that answers no data. Decided for this fix:
  `value-not-data` stands until that reason is on `main`; the release that renames it says so, since a
  caller may match on the name.
- **At every door.** The four functions read the answers through the same code, so `tableErAgree` and
  `scenarioCitationsResolve` throw the refusal whether they report, warn or hand their findings back, and
  `tableErStats` and `scenarioCitationStats` throw it too. No receipt is made.
- **The host says what the function answered, for these two functions only** (`written`, `NAMED` in
  `glue.ts`). The answer of every other function of the caller's, gherkin↔ts's three among them, is written
  as 1.0 wrote it: `undefined` as `null`, the rest by `JSON.stringify`, which throws where it threw. So what
  those functions are handed has not changed, by construction and not by a list of shapes.
  - Why so narrow: the first writing of this fix named values for every function, and walked an object's own
    members where `JSON.stringify` unwraps a boxed primitive and asks `toJSON`; `include` answering
    `new Boolean(true)` reached gherkin↔ts's reader as a record, which it reads as false, and a finding that
    1.0.5 and stock both report was gone. The second imitated `JSON.stringify` and still differed from it (a
    bigint and an object that holds itself threw in 1.0.5 and were read as false; a function with a `toJSON`;
    a boxed value of another realm; a record with a `then`). Two reviews found them. A reader that does not
    decide the kind must be handed what it was written against.
  - For the two functions, each value is first what `JSON.stringify` writes in its place (`asJson`): what a
    `toJSON` answers, of an object or a function, asked once, and the primitive of a `String`, `Number` or
    `Boolean` object of any realm. That is what 1.0.5 read, and is read right here.
  - `undefined` is `null`, as it was. `null` is `{ $null: true }`. This is the other way round from
    eess-md's host, which sends `undefined` tagged and `null` bare: this wire keeps `undefined` bare, as 1.0
    sent it and as a host whose "none" is `null` sends it. A host written "as eess-md's" would send
    `{ $undefined: true }`, which this engine reads as an object, and refuses.
  - `{ $number }` for `NaN` and the infinities, `{ $bigint }`, `{ $opaque }` for a function or a symbol,
    `{ $deep }` for what is nested deeper than a list of records and their members (which also ends a value
    that holds itself): eess-md's host's names for the same values. `{ $opaque: 'promise' }` is new here,
    for a `Promise` of any realm; a record that merely has a `then` is a record.
  - A name is a record of that one member, as the kernel's reader has it, so a citation
    `{ path, $null: true }` is a citation. A caller's own record of one member so named
    (`{ $null: true }`) is sent with `$own` beside it: the engine reads a record, never a name.
  - A record's member that is `undefined`, or whose `toJSON` answers `undefined`, is left out, which is how
    stock's spread of the record and `JSON.stringify` read it. Only a record's own members are read, so a
    citation whose `path` is a getter of its class has "no `path` of its own".

  What the two functions do with the shapes that leaked, each read right or refused by name, never none:

  | the answer                                                 | `entity`                         | `extract`                                                                            |
  | ---------------------------------------------------------- | -------------------------------- | ------------------------------------------------------------------------------------ |
  | a bigint, a `BigInt` object                                | refused: "a bigint", "an object" | refused; as a `path`: refused; as another member of a citation: the citation is read |
  | an object that holds itself                                | refused: "an object"             | refused; as another member of a citation: the citation is read                       |
  | a function with a `toJSON`                                 | what the `toJSON` answers        | what the `toJSON` answers                                                            |
  | a `String` object of another realm                         | the name                         | as a `path`: the path                                                                |
  | a record, or a list, with a `then` member                  | refused: "an object"             | the citation, the list                                                               |
  | a `Promise`, of any realm                                  | refused: "a promise (…)"         | refused: "a promise (…)"                                                             |
  | the object `{ $null: true }`, `{ $opaque: 'function' }`    | refused: "an object"             | refused; as a citation: "no `path` of its own"                                       |
  | an object whose `toJSON` answers `null`, an invalid `Date` | `null`: passed over              | refused: "null"                                                                      |

- **An `extract` that is no function is refused** (`rule-kind-not-ported`, as `entity` already was), with
  what it is. `null` and `undefined` are the option left out, as stock's `??` reads them. `extract: NaN` and
  `extract: Symbol()` were refused before this fix, by `value-not-data`, where the arguments are written:
  that path is older and is left as it is.

### What was decided, form by form

Stock is the measure of what "none" means; where stock itself did not fail, the option's type is.

| answer                                                 | stock              | now              | why                                                                                                   |
| ------------------------------------------------------ | ------------------ | ---------------- | ----------------------------------------------------------------------------------------------------- |
| `entity`: `undefined`                                  | passed over        | passed over      | the option's own words                                                                                |
| `entity`: `null`, the document has no diagram          | passed over        | passed over      | nothing to compare; green and right in every version                                                  |
| `entity`: `null`, the document has a diagram           | **a finding**      | **passed over**  | on purpose, a decided answer of this record: see below                                                |
| `entity`: a number, a list, an object, a function      | a finding          | refused          | stock's finding named `'[object Object]'`: a refusal says what is wrong                               |
| `entity`: a promise                                    | a finding          | refused          | named as a promise                                                                                    |
| `entity`: `''`                                         | a finding          | the same finding | a text                                                                                                |
| `entity`: a `String` object, an object with a `toJSON` | a finding          | read             | what `JSON.stringify` wrote of it, which 1.0.5 read                                                   |
| `extract`: `[]`, `[{ path, title: undefined }]`        | read               | read             | the type                                                                                              |
| `extract`: `null`, `undefined`                         | `TypeError`        | refused          | stock threw; its "none" is `[]`                                                                       |
| `extract`: no list, or a citation that is no record    | `TypeError`        | refused          | both fail the call; the refusal names the line                                                        |
| `extract`: a list with a hole                          | `TypeError`        | refused          | 1.0.5 read the list without the hole                                                                  |
| `extract`: a `title` that is no text                   | looked for as text | refused          | the type; read as text it names a scenario no file has                                                |
| `extract`: a `path` that is a `String` object          | read               | read             | as `JSON.stringify` wrote it                                                                          |
| `extract`: `''`                                        | **no citation**    | **refused**      | on purpose: a text is no list, and "an empty text" as none would be the one kind read by its content  |
| `extract`: a `Set`, a generator                        | **iterated**       | **refused**      | on purpose: the type is an array; 1.0.5 read them as no citation, so no caller of 1.0 loses a reading |
| `extract: null` (the option)                           | the default        | the default      | stock's `??`                                                                                          |
| `extract: 5`, `'x'`, `{}`, `false` (the option)        | `TypeError`        | refused          | both fail the call                                                                                    |

**`entity` answering `null` is none, as `undefined` is.** Decided 2026-12-26, after review. It is what
`m && m[1]` answers for a document with no heading. For a document with no diagram every released version and
stock passed it over, green and right. Python's `None` arrives as `null` and is none. And it opens no risk
`undefined` does not already have. Where the document has a diagram stock reported
`erDiagram does not declare entity 'null'`: that was JavaScript writing the value into a message, not a
judgement of the document, and this one form now differs from stock on purpose. No recorded case holds it
(below), so no `decided.json` is written: this paragraph is the decision.

Two more rows differ from stock on purpose and can turn a call that stock passed into a refusal: `extract`
answering `''`, and `extract` answering an iterable that is no array. Under 1.0.5 both already read as no
citation.

**What 1.0.5 read and this refuses** is every bold row of the Symptom tables but that of `entity` answering `null`, wherever the function answered
so, also for a document or a line with nothing to find: an `extract` that answers `null` for a line without a
citation was green and right in 1.0.5 (stock threw), and throws now. The changeset lists each with what to
write instead.

For `entity`, a refusal stands where stock made a finding. Both fail the run. The finding is not
reproduced because its text came from JavaScript's writing of the value (`'[object Object]'`,
`'JobSchedule'` for a list of one), which names a cause the caller does not have.

No recorded case holds a function that answers another kind: the recorded calls of these four functions
know a caller's function only by its exact text (`KNOWN_FUNCTIONS` in
`native/crates/eess-crossvalidate-native/tests/function_cases.rs`). So no recorded answer changes, and no
decided answer is written.

`native/code-quality/baseline.json`: this crate's duplicated lines are lowered to what the ratchet counts
now, as it asks when a count falls. What `main` counted before this change was not measured.

### If the host's naming does not hold

Should naming the values prove unsound again, this fix is reduced to the engine's check of answers that
arrive as plain JSON of another kind (numbers, booleans, texts, lists, records), with the host writing every
answer as 1.0 did. That version would leave these forms of this bug open, to be recorded as a bug of their
own, because `JSON.stringify` writes each as `null` or leaves it out, which is what `undefined` is:

- `entity` answering `NaN`, an infinity, a function or a symbol: read as `undefined`, the document passed
  over.
- an `extract` citation whose `title` is a function or a symbol: the member is left out, and the citation
  read as one of the whole file.

It would also name a promise "an object", and it could not tell `null` from `undefined` for `extract`
(both refused, rightly). Everything else in the Symptom tables it closes.

## Verification

- [x] Red test written first, through the public functions:
      `packages/crossvalidate/tests/an-answer-of-another-kind.test.ts`. Its first 80 tests: 74 red on `main`.
      After the first review 123 tests, 21 of them red on the first writing of this fix. After the second
      188, 22 of them red on the second writing. All green now.
- [x] The engine's own tests, in `call.rs`: `an_entity_of_another_kind_refuses_the_call`,
      `an_extract_of_another_kind_refuses_the_call`, `an_extract_that_is_no_function_refuses_the_call`,
      `a_citation_with_a_member_named_as_a_tag_is_a_citation`, `a_line_is_named_by_its_place_and_its_text`.
- [x] What stays: `undefined` and `null` pass a document over, `[]` cites nothing, a `title` that is
      `undefined` is a citation of the file, `extract: null` is the default. Each has a test.
- [x] The three functions of gherkin↔ts are handed an answer as 1.0 handed it. Each shape two reviews found
      has a test that asserts what 1.0.2 gives: a `Boolean` or `String` object, of this realm and another,
      an object or a function with a `toJSON`, and a record with a `then` give the findings of `true` or of
      the plain record; a bigint and an object that holds itself throw.
- [x] The same shapes for `entity` and md↔gherkin's `extract`: each row of the table above has a test.
- [x] Each refused answer is refused where the preset warns (`report: 'warn'`), too.
- [x] The package's other tests are unchanged and green.
- [ ] deferred→[bug 1041](../1041-gherkin-ts-reads-an-answer-of-another-kind-as-none.md): the same reading
      in the three functions of gherkin↔ts (`extract`, `include`, `isExempt`), measured there. It needs a
      decision this fix does not: stock read `include` and `isExempt` by truthiness.
- [ ] dropped-on-purpose: a planted-fault row. This crate has no matrix of them on `main`; the proof that
      the tests can fail is that they were red on the engine before the fix.

Deferred: [bug 1041](../1041-gherkin-ts-reads-an-answer-of-another-kind-as-none.md)
