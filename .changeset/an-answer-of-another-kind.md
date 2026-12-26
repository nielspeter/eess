---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-crossvalidate': patch
---

`tableErAgree` and `scenarioCitationsResolve` no longer pass a document or a line over when the function
you gave them answers a value of another kind than its type says (bug 1040). In 1.0.0 to 1.0.5 such an
answer was read as "none": the document's entity was not compared, or the line cited nothing, the finding
was gone and the call was green. The engine before 1.0 reported it or threw.

TypeScript's types forbid each of these answers, so a typed rule file reaches them only where the answer is
typed `any` (`JSON.parse`, an untyped import) or, for `null` and `undefined`, where `strictNullChecks` is
off. A rule file in JavaScript reaches all of them.

**A check that was green can turn red, though you changed nothing.** The call now throws, naming the
function, what it answered, the document or line it was asked of, and what it answers:

```
eess-native declined rule "tableErAgree()" (value-not-data): tableErAgree()'s `entity` answered the number 5 for the document docs/job.md. It answers a text, the name of the entity the document describes, or `undefined` to pass the document over. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function.
```

`tableErStats` and `scenarioCitationStats` throw the same, and so do the two presets with
`report: 'return'` and `report: 'warn'`. Nothing waives it.

Every answer 1.0.0 to 1.0.5 read, and this version refuses:

| the function answers                                                              | 1.0.0 to 1.0.5 read it as               | write instead                              |
| --------------------------------------------------------------------------------- | --------------------------------------- | ------------------------------------------ |
| `entity`: `false`, `0`, another number, `true`, a list, an object                 | no entity: the document was passed over | the name as a text, or `undefined` to skip |
| `entity`: a promise (an `async` function)                                         | no entity: the document was passed over | a function that is not `async`             |
| `extract`: `null`, `undefined`, `''`, another text, a number, `true`              | a line that cites nothing               | `[]` for a line that cites nothing         |
| `extract`: one citation that is not in a list, a `Set`, a generator               | a line that cites nothing               | an array of the citations                  |
| `extract`: a promise (an `async` function)                                        | a line that cites nothing               | a function that is not `async`             |
| `extract`: a list with a hole, or with an item that is no `{ path }`              | the list without that item              | an array of `{ path, title? }` only        |
| `extract`: a citation whose `path` is no text                                     | the list without that citation          | `path` as a text                           |
| `extract`: a citation whose `title` is `null`, a number or another value, no text | a citation of the whole file            | leave `title` out, or give it as a text    |
| the option `extract: 5`, or any other value that is no function                   | the option left out                     | a function, or leave the option out        |

Where the function answered so for a document or a line that had nothing to find, the call was green and
right, and it throws now all the same: `(line) => line.includes('.feature') ? cite(line) : null` must
answer `[]`, and `(doc) => m !== null && m[1]` must answer `undefined` where it answered `false`.

Unchanged:

- `entity` answering `undefined`, and `entity` answering `null`, pass the document over. `null` is what
  `m && m[1]` answers; it is read as `undefined` is.
- `extract` answering `[]`, or a citation whose `title` is `undefined`.
- `extract: null` or `undefined` as the option left out.
- A `String` object, and an object with a `toJSON`, are read as what `JSON.stringify` writes of them.

**What to do:** upgrade and run your checks. Where one throws this way, correct the function as the table
says. Then read the findings: the document or line that was passed over may have one that was never shown.

Against the engine before 1.0: it threw a `TypeError` for most of these, and made a finding that named
`entity`'s answer (`erDiagram does not declare entity '5'`). It read an `extract` that answered `''`, a `Set`
or a generator, which are refused, and it reported `entity` answering `null` for a document with a diagram
(`… entity 'null'`), which is passed over.

The same reading in `scenarioTestsResolve`, `scenariosCovered` and `scenarioExemptionsCurrent` is not fixed
here: bug 1041.
