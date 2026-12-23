# Bug 0915: a name that one run alone has reds its rule, declared missing or not

## Status

- **State:** Draft
- **Severity:** Medium — a right rule is red in a workspace, and what its finding says to do makes another finding. A rule over the one member (`project("b")`) is right.
- **Origin:** self-found · task 105 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-23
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

`PyRule::collect` (`native/crates/eess-py-native/src/judge.rs`) asks `faults` in each run, and adds what each says to the rule's findings. The
run of `a` has no `only_b`, so the name is dead there; the run of `b` has it, so the declaration has expired there.

## Fix

Not built. A name is one of the rule's and not of a run: it names nothing where every run says so, it has expired where any run finds it, and
it is not known where some run cannot say and none finds it. An import that another run alone resolves is already told apart
("only another run of pytest finds `x`", task 97).

## Verification

- [ ] Red test written first: the first row is judged with no finding of the rule itself, and the second has expired.
- [ ] A name that no run has names nothing, said once.
- [ ] The law of `tests/rule_runs.rs` (one request equals the runs asked one by one) says what it then holds of a rule's own names.

## References

- [bug 0790](./fixed/0790-the-runs-law-is-red-where-two-runs-read-one-file-as-two-modules.md), of the same law.
