# Bug 0787: eess-py applies a project's root twice

## Status

- **State:** Fixed — 2026-12-18, on the branch `eess-py-align-1`: the Python runtime sends the process's working
  directory, and the roots and runs written from it, as every host of the family sends them.
- **Severity:** High. A rule judged another tree than the one its author named, without saying so: in Python's
  usual layout, `project("pkg")` over `pkg/pkg/` judged the package and not the project, and `project("src")`
  was refused wherever `src/src` did not exist.
- **Origin:** self-found · the audit of eess-py against the family of 2026-12-18 (its item 3), on
  [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 97, 56 and 57
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

## Symptom

From above a project `pkg` that holds its package `pkg/pkg/` and its tests in `pkg/tests/`:

```python
modules(project("pkg")).that().reside_in("tests/**").should().not_import(stdlib()).check()
```

fails with `this rule examined zero units — reside_in('tests/**') matches no file`, for the walk read
`pkg/pkg/`. From the project's folder, `project("pkg")` (its package) is refused: `project({ root: "pkg" })
is no folder in …/pkg/pkg`. `eess check` says the same of the same rule file.

## Reproduction

`packages/py/tests/test_terminals.py`'s `test_a_projects_root_is_read_from_the_folder_the_rules_run_in` and
`packages/py/tests/test_cli.py`'s `test_a_projects_root_is_read_from_the_folder_eess_check_is_run_in`, each from
above the project and from its folder. On the branch before the fix all four are red: the two from above
examine zero units, the two from the project's folder are refused.

## Root cause

`Terminals.request()` (`packages/py/src/eess_py/_runtime.py`) sent the project's folder
(`Path(root).resolve()`) as the request's `cwd`, and the plan's `project({root})` still carried `root`, which
the engine reads from `cwd` (`native/crates/eess-py-native/src/project.rs`, `load`): the root was applied
twice. Every TypeScript host sends the process's working directory (`process.cwd()`, `ask` in
`packages/core/src/native-seam.ts`), and so did the runtime's own `_subject`. No test named a root that is
there: the two that named one named `"nothere"`, whose refusal (`no-working-directory`) was this bug's.

## Fix

The request's `cwd` is `os.getcwd()`. The roots and the run folders, which `eess_py._roots` derives from the
project's folder, are written from the working directory as the plan writes the project's root
(`Project.written`): `tests` under `project("pkg")` is `pkg/tests`. A path that climbs (`..`), out of the
project's folder or from a root that climbs, is written from the folder's real path, as the operating system reads
`..`: the first fix joined it to the root as written and cancelled `link/..` as text, so under `project("link")`, a
link to `real/pkg`, the root `real/` that pytest derives was sent as the working directory, where a package of the
same name answered the import and the rule passed (the enforcement review's B1). The engine is unchanged: it already read
`root` from `cwd`, as the random comparison's requests show. An interpreter's relative `sys.path` entry is now
read from the folder Python reads it from, not the project's. A project folder that is not there is the
engine's refusal, "`project({ root: "nothere" })` is no folder in …", named `rule-kind-not-ported` by the host,
which is [bug 0784](../0784-a-rule-written-wrong-is-refused-as-not-ported.md)'s.

## Verification

- [x] Red test written first: the four cases above, red on the branch before the fix as the Symptom says.
- [x] The review's B1, red first: `test_terminals.py`'s
      `test_a_root_above_a_project_reached_through_a_link_is_read_where_the_link_leads` passed through the link where the
      same project by its own name fails; it fails through both now, on the same import.
- [x] eess-py's tests and mypy `--strict`, on Python 3.12 and 3.15; the trial copy as before.

Deferred: none.
