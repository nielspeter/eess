# Bug 0939: a name under a package that sets its own `__path__` is said to name nothing

## Status

- **State:** Draft
- **Severity:** Low: a false red with a wrong remedy, of a shape few projects have. The rule is never green for it, and `.expect_missing(…)` takes the finding away.
- **Origin:** self-found · building [bug 0915](./fixed/0915-a-name-that-one-run-alone-has-reds-its-rule-both-ways.md)
- **Reported:** 2026-12-23
- **Scope:** eess-py: `not_call`, `not_read`, `have_decorator`, `call`.

## Symptom

`plug/__init__.py` sets its `__path__` from the environment (`__path__ = os.environ["PLUGS"].split(":")`), so its modules lie in folders that eess-py cannot know.
`app/main.py` has `import plug.part` and calls `plug.part.go()`. Measured 2026-12-23 through `violations()`:

| rule                                     | what is said of the name                                                                                                                                               |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `not_call("plug.part.go")`               | names nothing: `plug` binds no `part`. Fix: "Correct the name: `plug` has `os`"                                                                                        |
| `not_read("plug.part.go")`               | the same                                                                                                                                                               |
| `not_import(modules_named("plug.part"))` | whether it names a module is not known: no folder holds `plug.part`, and the package `plug` sets, or may set, its own `__path__`                                       |
| `not_call("ext.part.go")`                | the same as the first: `ext` binds no `part`. `ext/__init__.py` is the documented `__path__ = extend_path(__path__, __name__)`, with `from pkgutil import extend_path` |

A module that a folder of the path does hold is found, so this is said only of one that eess-py does not find. Where `ext` gets `extend_path` by
`__import__('pkgutil')`, nothing is said of any name under it, not even of a misspelt one.

The first is wrong twice. The name may be right, and the same rule finds the call `plug.part.go()` on line 4 of `app/main.py`, which it has just said cannot be there.

## Root cause

`is_there` (`native/crates/eess-py-native/src/defined.rs`) asks each module the name starts with, the longest first. `plug.part` is declined, with the reason. The next, `plug`,
is found, and its answer is given at once: it binds no `part`. The reason that was kept is said only where no module of the name is found at all.

## Fix

Not built. Where a longer module of the name was declined, and the module found does not have the name, the answer is the declined one's: not known, and why. That is what
`modules_named` says already.

## Verification

- [ ] Red test written first: the first, the second and the last row say what the third says.
- [ ] A name that `plug` binds itself (`plug.os`) is still there, and one under a package that sets no `__path__` still names nothing.
- [ ] A misspelt name under a package that calls `extend_path` through `__import__` is not passed over in silence.
