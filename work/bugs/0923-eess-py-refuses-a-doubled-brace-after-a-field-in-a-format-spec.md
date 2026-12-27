# Bug 0923: eess-py refuses a doubled brace after a field in a format spec, which Python runs

## Status

- **State:** Draft
- **Severity:** Low — a false refusal: every rule over such a file is red, and nothing suppresses it but leaving the file out. No real file was found to have one: none of the 10,405 files of the
  wide comparison, nor of the 62,604 of a developer's machine that the review read.
- **Origin:** the enforcement review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 7 (2026-12-23), short f-strings made from every combination of a small alphabet; older than
  that task
- **Reported:** 2026-12-23

## Symptom

```python
f'{x:{w}{{>}'
```

CPython 3.12 to 3.15 run it: the spec of `x` is what `w` holds, then `{>`. eess-py says that the file cannot be parsed, a syntax error, "Expected an expression". So with `f'{a:{b}{{}'`.
Of the 58,773 short f-strings that the review made, this is 795 on 3.12 and 3.13, and 838 on 3.14 and 3.15.

## Root cause

In a format spec `{{` opens a field, not a brace, for both: `f'{x:{{>}'` is refused by both. But CPython's tokenizer forgets that it is in the spec once a field in it has closed (`in_format_spec` of `Parser/lexer/lexer.c`), so
what follows that field is read as the text outside a spec is, where `{{` is one brace. Ruff's lexer knows the spec to its end. The same forgetting ends a line break's part in 3.12, which patch 7 of
the vendored lexer reads as CPython does.

## Fix

Not built: a patch of the vendored lexer, in `lex_interpolated_string_middle_or_end` (`src/lexer.rs`), where patch 7 tells already whether a field has closed in the spec. A `}}` there is no brace: `f'{x:{w}}}'` is refused by both.

## Verification

- [ ] `f'{x:{w}{{>}'` and `f'{a:{b}{{}'` are cases of `py-parse/grammar`, beside `f'{x:{{>}'`, answered as CPython answers them.

Deferred: none.
