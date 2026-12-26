---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-crossvalidate': patch
---

`tableErAgree` and `scenarioCitationsResolve` no longer pass a document or a line over when the function
you gave them answers a value of another kind than its type says (bug 1040). In 1.0.0 to 1.0.5 such an
answer was read as "none": the document's entity was not compared, or the line cited nothing, the finding
was gone and the call was green. The engine before 1.0 reported it or threw.

What was read as none, and is now refused:

- `entity` answering anything but a text or `undefined`: `null`, a number, a list, an object.
- `extract` answering anything but a list of `{ path, title? }` with a text for each: `null`, `undefined`,
  a text, one citation that is not in a list, a `path` that is no text, a `title` that is `null` or no text.
- an `extract` option that is no function (`extract: 5`), which was read as the option left out.

TypeScript's types forbid each of these, so a typed rule file reaches them only where the answer is typed
`any` (`JSON.parse`, an untyped import) or, for `null`, where `strictNullChecks` is off. A rule file in
JavaScript reaches all of them.

**A check that was green can turn red, though you changed nothing.** The call now throws, naming the
function, what it answered, the document or line it was asked of, and what it answers:

```
eess-native declined rule "tableErAgree()" (value-not-data): tableErAgree()'s `entity` answered null for the document docs/job.md. It answers a text, the name of the entity the document describes, or `undefined` to pass the document over. An answer of another kind is not read as none, since the call would pass without what it was asked of: correct the function.
```

`tableErStats` and `scenarioCitationStats` throw the same, and so do the two presets with
`report: 'return'`. Nothing waives it.

**What to do:** correct the function. To pass a document over, `entity` answers `undefined`, not `null`.
For a line that cites nothing, `extract` answers `[]`, not `null`, `undefined` or `''`. Then read the
findings: the document or line that was passed over may have one that was never shown.

Unchanged: `entity` answering `undefined`, `extract` answering `[]` or a citation whose `title` is
`undefined`, and `extract: null` or `undefined` as the option left out.

Two answers the engine before 1.0 accepted are refused too, since the option's type is an array: `extract`
answering an empty text, and `extract` answering a `Set` or a generator. In 1.0.0 to 1.0.5 both were read
as no citation.

The same reading in `scenarioTestsResolve`, `scenariosCovered` and `scenarioExemptionsCurrent` is not fixed
here: bug 1041.
