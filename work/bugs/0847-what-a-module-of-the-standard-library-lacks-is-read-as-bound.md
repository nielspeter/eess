# Bug 0847: what an undotted module of the standard library lacks is read as bound

## Status

- **State:** Draft
- **Severity:** Low — measured: no false green found. The reviewer's form under a `with` is now a cause by
  [bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s
  `with` reading. In three other forms the engine reads the package as not binding the name. The arm the reviewer named was not reached
  by any probe.
- **Origin:** self-found · the re-check of pull request #401 (its F5), 2026-12-19
- **Reported:** 2026-12-19

## Symptom

`Modules::what_from_takes` (`native/crates/eess-py-native/src/bindings.rs`) reads what `from m import x` takes of a module of the
standard library found by its name (`Found::Stdlib`). It asks the environment only for a dotted `m`. Its `_ => Binds::Yes` covers every
undotted module, and so does the arm for any other found kind (`Builtin`, `Frozen`). The environment carries what each module of the
standard library holds (`named_stdlib_modules`, which the evaluator's `is_defined` reads), so the arm could ask it.

Measured on this branch's engine, with a package `os_top` whose `__init__.py` takes `util` from the standard library, a submodule
`os_top/util.py`, and `from os_top import util`. Python 3.13 raises in every form, at the package's own import:

| `__init__.py`                                                                                            | engine on `onlyImport(files("src/os_top/__init__.py"))` and `notImport(files("src/os_top/util.py"))`                                                   |
| -------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `with contextlib.suppress(ImportError): from os import nothere as util` (the reviewer's `v_suppress_os`) | a cause, since [bug 0840](./fixed/0840-a-name-bound-only-where-a-condition-holds-is-read-as-bound-in-a-package-whose-path-is-read.md)'s `with` reading |
| `from os import nothere as util` (`os` found as a file)                                                  | both red: reads the submodule as taken                                                                                                                 |
| `from sys import nothere as util` (built in)                                                             | both red: reads the submodule as taken                                                                                                                 |
| `from winreg import nothere as util` (another platform's)                                                | both red: reads the submodule as taken                                                                                                                 |

Each red reads the import as taking the submodule, where Python raises: a false red, never a pass.

## Reproduction

The probes above, in the form of `native/conformance/cases/py-rules/cycles`, judged by the seam's `judge` example.

## Root cause

No question is asked of an undotted module of the standard library, nor of a built-in or frozen one, as to whether it holds the name.

## Fix

Not designed. Ask `named_stdlib_modules` in those arms, where it says what the module holds, on both sides. The first step is to find a
form that reaches the arm and passes a rule, or to show by Python that none does.

## Verification

- [ ] A form that reaches the arm, decided by Python, as a case
- [ ] The random generator makes it
