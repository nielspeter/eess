# Bug 0913: `select()` answers "nothing" for a name that names nothing

## Status

- **State:** Draft
- **Severity:** Low — no Python author can reach it: eess-py has no `select()` yet, and only the seam's own request asks it.
- **Origin:** self-found · the review of the filter `call()` ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 105), its finding 8
- **Reported:** 2026-12-23
- **Scope:** eess-py's engine, `select` over `call` and `haveDecorator`.

## Symptom

`select` hands back elements and no finding, so it refuses what a rule would report of its selection
([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 6). Asked through the seam (`"select": true`):

| filter                                       | answer                             |
| -------------------------------------------- | ---------------------------------- |
| `call("subprocess.run")`, one call not known | refused, by the cause              |
| `reside_in("nope/**")`                       | refused: the glob matches no file  |
| `call("subprocess.runn")`                    | `{"judged": true, "elements": []}` |

The third is the misspelt name that a rule says is a finding. `have_decorator("functools.cachee")` answers the same.

## Root cause

`PyRule::selection` (`native/crates/eess-py-native/src/judge.rs`) asks the globs and the subjects left undecided, and never `faults`, which
says what is wrong with the names.

## Fix

Not built. `selection` asks `faults` of each run, and refuses with the first of them as it refuses a glob that matches no file. To be done
before eess-py gets a `select()`.

## Verification

- [ ] Red test written first: the third row is refused, by the words the rule's finding has.
- [ ] `have_decorator` of a name that names nothing is refused too.
- [ ] A name declared with `expect_missing()` is not.
