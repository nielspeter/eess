# Bug 0877: eess-py respells the author's words and the project's code

## Status

- **State:** Fixed — 2026-12-22, by task 43 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch
  `eess-py-words`.
- **Severity:** Low: wording, never a verdict. A finding quotes a line that the file does not hold, and a rule's `because`
  says another word than its author wrote.
- **Origin:** self-found, by the spike on what a hand-written Python predicate receives (task 58, the branch
  `eess-py-callbacks`): a function's own message came back in other words.
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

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
finished answer alone. A function's message ([plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 58) is the author's too.

**Task 43 did this.** A request carries the host's words, each message is built with them, and `answer_in_python`, which
rewrote the finished answer, is deleted.

## Verification

- [x] Red first through `eess check` and `.violations()`, on the engine and the package built from `eess-py` at `0f722e8d`,
      without task 43: the comment came back as `reside_in(a)`, the `because` as `reside_in(x)`, the `suggestion` as
      `except_handlers(x)`, and the rule's `id`, `app/our-notImport(x)`, as `app/our-not_import(x)`. Green with task 43:
      `packages/py/tests/test_words.py`,
      `test_what_the_author_wrote_and_the_code_says_come_back_letter_for_letter`, through `.violations()`, `.check()` and
      `eess check` on the terminal and in JSON, with names that are called and names that are not.
- [x] The engine's own steps still in Python's spelling: the same file's
      `test_what_a_finding_names_is_written_as_the_rule_is`, and the seam's
      `what_eess_py_says_names_no_typescript_spelling` over every recorded rule.
