# Bug 0938: a list of columns that came out empty asks for any table

## Status

- **State:** Draft
- **Severity:** Low — only where the list is computed and came out empty; written by hand it says what it does. A document with no table is still red.
- **Origin:** self-found · the second review of task 82's part b1 in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its item 8
- **Reported:** 2026-12-23

## Symptom

In TypeScript, over a document with one table, whose header is `X`:

| the rule                                                             | what it finds                            |
| -------------------------------------------------------------------- | ---------------------------------------- |
| `docs(c).should().haveTable({ columns: [] })`                        | nothing: any table has all of no columns |
| `sections(c).should().haveTable({ columns: [] })`                    | nothing                                  |
| `docs(c).should().haveTable({ columns: [] })` over one with no table | `no table with the required columns ()`  |
| `haveTableRowsSatisfying({ columns: {}, row })`                      | judges the rows of any table             |
| `rows(c, { columns: {} })`, the entry                                | gives a rule the rows of any table       |

So `columns: required.map((name) => new RegExp(name))` passes on every table when `required` is empty. A rule over `rows(c, { columns: {} })` that is carried from TypeScript to Python meets the
refusal there.

## Root cause

The engine asks that each column named is there, and none is named (`have_table` in `native/crates/eess-md-native/src/docs_rule.rs`; neither it nor TypeScript's builder says anything of an empty list).

## Fix

From Python it is refused where it is written, with what to write where any table will do (`pattern(".")`): `FILLED` in `scripts/api/python-layout.mjs`, `Takes(filled=…)` in
`packages/core/python/src/eess/_values.py`. In TypeScript it is not refused: an author who writes `columns: []` for "a table, whichever" would have a red rule after an update, so it is a
break for a major release of eess-md, or a warning before one.

## Verification

- [x] From Python: `test_a_rule_that_says_nothing_is_no_pass` in `packages/md/python/tests/test_md_judged.py`.
- [ ] From TypeScript: decided with eess-md's next major release, and each row of the table refused by name.
