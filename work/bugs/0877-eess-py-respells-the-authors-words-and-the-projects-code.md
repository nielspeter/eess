# Bug 0877: eess-py respells the author's words and the project's code

## Status

- **State:** Draft. Measured. Expected to be closed by task 43 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), built on the branch
  `eess-py-words`: see Fix.
- **Severity:** Low: wording, never a verdict. A finding quotes a line that the file does not hold, and a rule's `because`
  says another word than its author wrote.
- **Origin:** self-found. [Spike 0875](../spikes/0875-what-a-hand-written-python-predicate-receives.md): a function's own
  message came back in other words.
- **Reported:** 2026-12-22

## Symptom

The engine writes its own steps as Python spells them (`resideIn(` becomes `reside_in(`), and it does so over every text of
its answer: also over what the author wrote and what the project's code says.

| written                                                        | reported                                        |
| -------------------------------------------------------------- | ----------------------------------------------- |
| `because="our JavaScript helper resideIn(x) reads them"`       | `our JavaScript helper reside_in(x) reads them` |
| `suggestion="call exceptHandlers(x) of our own"`               | `call except_handlers(x) of our own`            |
| the comment `# type: ignore[resideIn(a)]`, quoted in a finding | `# type: ignore[reside_in(a)]` gives no reason  |

## Reproduction

A project whose `app/a.py` is `x = 1  # type: ignore[resideIn(a)]`, and:

```python
RULES = [
    comments(project(".")).that().reside_in("app/**").and_().are_type_ignores()
    .should().have_a_reason()
    .rule(id="a/words", because="our JavaScript helper resideIn(x) reads them",
          suggestion="call exceptHandlers(x) of our own")
]
```

`eess check` prints the three texts of the right column.

## Root cause

`answer_in_python` (`native/crates/eess-py-native/src/words.rs`) walks the whole answer and gives each text to `in_python`,
which turns a name wherever it is followed by `(`. The file's own comment says "a name the project's code quotes is left as
it is written"; that holds only where the code does not call it.

## Fix

Turn the engine's own words where they are made, before the author's and the code's are put into them, and leave the
finished answer alone. A function's message ([plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 58) is the author's too.

**Task 43 does this.** On `eess-py-words` a request carries the host's words, each message is built with them, and
`answer_in_python`, which rewrote the finished answer, is deleted. No test of that branch asks for the three rows above yet:
its `packages/py/tests/test_words.py` holds the engine's own words. This record closes with task 43's pull request once that file has
the test below.

## Verification

- [ ] Red first through `eess check`, on a tree without task 43: a rule with the `because` and the `suggestion` above over
      the comment above, each of the three texts reported as written.
- [ ] The engine's own steps still in Python's spelling (`words.rs`'s tests).
