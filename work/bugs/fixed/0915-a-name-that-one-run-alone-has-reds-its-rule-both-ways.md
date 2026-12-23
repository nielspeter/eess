# Bug 0915: a name that one run alone has reds its rule, declared missing or not

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-run-names`, for task 105 of [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Severity:** Medium — a right rule is red in a workspace, and what its finding says to do makes another finding. A rule over the one member (`project("b")`) is right.
- **Origin:** self-found · task 105 of [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23
- **Scope:** eess-py, a project with more than one run of pytest (`runs="members"`): `not_import(modules_named(…))`, `not_call`, `not_read`, `have_decorator`, `call`.

## Symptom

A workspace of two members, `a` and `b`. Pytest's configuration in each puts its own folder on `sys.path` (`pythonpath = ["."]`), and
`b/only_b.py` defines `go`. Over `project(".", runs="members")`, 2026-12-23:

| rule                                                    | finding of the rule itself                                                                   |
| ------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `not_call("only_b.go")`                                 | names nothing: `only_b` is neither a module of the project nor installed in this environment |
| `not_call("only_b.go")`, `.expect_missing("only_b.go")` | `.expect_missing("only_b.go")` has expired: `only_b.go` is `only_b`'s `go`                   |

`not_import(modules_named("only_b"))` and `not_read("only_b.go")` answer the same. Neither form can be green, though the rule names a
function that is there. Over `project("b")` the first has no such finding.

## Root cause

`PyRule::collect` (`native/crates/eess-py-native/src/judge.rs`) asked `faults` in each run, and added what each said to the rule's findings. The
run of `a` has no `only_b`, so the name is dead there; the run of `b` has it, so the declaration has expired there.

## Fix

A name is the rule's and not a run's, so it is asked of every run together (`of_the_runs`, `native/crates/eess-py-native/src/imports.rs`), once for the rule and before any
run judges:

- A run that has nothing to say of the name has it: then it is right, whatever the others say.
- A name declared missing is wrong where any run has it.
- Where no run has it and one cannot say, that is not known, in that run's words.
- Where every run says that it is nothing, the run that finds the most of it says why: `` `only_b` binds no `gone` ``, and not that `only_b` is no module, which holds of another run.
  A method of a class's objects is found whole.

An import that only another run resolves is still told apart where it stands ("only another run of pytest finds `x`", task 97).

## Verification

- [x] Red first: `a_name_that_one_run_alone_has_is_the_rules_name` (`judge.rs`), over three runs. Before the fix a right name was red, and a wrong one was said twice, with two reasons that contradict each other. Each is now said once, or not at all.
- [x] `test_a_name_that_one_member_alone_has_is_right_and_no_missing_one` (`packages/py/tests/test_terminals.py`), through `violations()` and `check()`.
- [x] The law of `native/crates/eess-py-native/tests/rule_runs.rs` says what it now holds of a rule's own names: each run is asked alone, and the names combined by hand.
- [x] Seven sabotage rows, and two whose text moved.

## References

- [bug 0790](./0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md), of the same law.
