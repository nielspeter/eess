# Bug 0915: a name that one run alone has reds its rule, declared missing or not

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-run-names`, for task 105 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Severity:** Medium — a right rule is red in a workspace, and what its finding says to do makes another finding. A rule over the one member (`project("b")`) is right.
- **Origin:** self-found · task 105 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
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

A name is the rule's and not a run's, so it is asked once for the rule, of the runs whose files the rule's globs select, before any run judges
(`of_the_runs`, `native/crates/eess-py-native/src/imports.rs`):

- A run that has nothing to say of the name has it: then it is right, whatever the others say.
- A name declared missing is wrong where any of them has it.
- Where none has it and one cannot say, that is not known, in that run's words.
- Where each says that it is nothing, that is said once, by the run that finds the most of it: `` `only_b` binds no `gone` ``, and not that `only_b` is no module, which holds of another run.
  A method of a class's objects is found whole. Where two find as much and would correct the name differently, the fix says what each run holds, each by its folder.

**A run of which the rule's globs select no file has no say** (decided 2026-12-23 by the coordinator of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), after the enforcement review of this fix). Each member may have an `app`,
and only `b`'s an `app/db.py`. A rule over `a/**` that forbids `app.db` guards nothing in `a`, and says so, as it does over `project("a")` ([ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)). A rule that `a` may not
use `b`'s `only_b` is told that only another run finds it, and declares it with `.expect_missing("only_b")`; an import of it in `a` is found all the same. Where the globs select no file of any run, each run is asked.

Two things of that choice, from the second look of the same review:

- The globs decide, and not what the files hold. At first a run had a say where the rule selected something in it, so a rule over every
  file that forbids a call of `only_c.go` was red while no file of `c` held a call: a right name, and no way to select more. `c` has a say now.
- A name declared missing for `a` is no longer checked: where `b` renames `only_b`, the rule over `a/**` stays green and guards nothing. It is as
  with any name another environment holds.

An import that only another run resolves is still told apart where it stands ("only another run of pytest finds `x`", task 97).

Left as it was: whether a `not_call` forbids nothing beside a `call` that keeps other names is asked of every run, the runs without such a call as well
(`a_not_call_that_one_run_can_find_is_not_said_to_forbid_nothing`).

## Verification

- [x] Red first: `a_name_that_one_run_alone_has_is_the_rules_name` (`judge.rs`), over three runs, with 19 names. Before the fix a right name was red, and a wrong one was said twice, with two reasons that contradict each other. Each is now said once, or not at all.
- [x] `test_a_name_is_asked_of_the_runs_a_rule_selects_something_in` (`packages/py/tests/test_terminals.py`), through `violations()` and `check()`.
- [x] The law of `native/crates/eess-py-native/tests/rule_runs.rs` says what it now holds of a rule's own names: each run is asked alone, and the names combined by hand. So does the law of the runs in
      `native/conformance/record/py/random_rules.py`, over projects made at random; its first form still held what the fix changes, and the review found that. Seed 915 (80 projects, 3.12) meets
      17 names that some of the runs have and some have not: no rule breaks the law. With a name that one run has planted as nothing, it says 11 differences; with every run asked, 20.
      That seed was red for one other reason, in the law of the cycles: [bug 0970](./0970-the-random-comparison-asks-for-a-cycle-through-a-package-that-sets-its-own-path.md).
- [x] Thirteen sabotage rows, each red under `cargo test -p eess-py-native --lib a_name_that_one_run_alone_has_is_the_rules_name`, and two whose text moved.

## References

- [bug 0790](./0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md), of the same law.
