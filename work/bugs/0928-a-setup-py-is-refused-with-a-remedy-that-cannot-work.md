# Bug 0928: a project with a `setup.py` is refused with a remedy that cannot work

## Status

- **State:** Draft
- **Severity:** High — every rule of such a project is refused, SQLAlchemy's among them, and following the refusal's words gives the same refusal.
  It fails closed: nothing passes that should not.
- **Origin:** self-found · the adopter's review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23
- **Scope:** eess-py, `packages/py/src/eess_py/_roots.py`. eess-ts reads no build backend.

## Symptom

A project whose `setup.py` says `package_dir={'': 'lib'}`, with no `pyproject.toml` or with one that names
`setuptools.build_meta` and nothing of the layout. Measured on 2026-12-23, Python 3.12:

| The project                                              | Every rule                |
| -------------------------------------------------------- | ------------------------- |
| `project(".")`                                           | refused, `RootsNotRead`   |
| `project(".", script_dirs=["lib"])`, as the refusal says | refused in the same words |
| `[tool.setuptools.package-dir]` with `"" = "lib"`        | judged                    |

```
`pyproject.toml`: a `setup.py` may state the layout in code, which eess-py does not run; state it in `[tool.setuptools]` or
`setup.cfg`, or name the folder in `script_dirs`
```

Where there is no `pyproject.toml` the refusal names one all the same. SQLAlchemy is laid out so, and none of five rules on it was judged.

## Root cause

`_setuptools` in `_roots.py` refuses where a `setup.py` stands and neither `[tool.setuptools]` nor `setup.cfg` states a layout. It is
not told what `script_dirs` gives, and `roots` reads that after the installed projects.

## Fix

Not built. One of two: `script_dirs`, where given, stands for the layout the `setup.py` may state, and the root's reason says that
the caller gave it; or the remedy is taken out of the refusal. The first keeps the way that needs no change to the project's own
configuration. The refusal names the file that is there.

## Verification

- [ ] Red test written first: the refusal's own remedy, followed in a copy of the project, is judged (both halves: a forbidden import in `lib/` is found).
