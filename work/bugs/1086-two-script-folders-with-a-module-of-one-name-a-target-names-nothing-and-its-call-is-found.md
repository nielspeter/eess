# Bug 1086: two script folders with a module of one name: a target names nothing, and its call is found

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project, twice. Recorded as seen: the cause is not read from the code.
- **Severity:** Low. No pass was seen: both rules are red. One rule says two things of one name that cannot both hold, and a call is found in a file that Python cannot import. Whether a rule can pass by it was not looked for.
- **Origin:** self-found · reproducing the asks of [proposal 038](../proposals/038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md), 2026-12-28. The shape is the one a second Python adopter's trial described: folders of scripts that each hold helper modules of the same names.
- **Reported:** 2026-12-28

## Symptom

Two folders of scripts, each with its own `scale.py`, and a test that imports `scale`:

```
trials/first/scale.py     def weight(): …
trials/first/run.py       import scale; print(scale.weight())     prints 1
trials/second/scale.py    def mass(): …
trials/second/run.py      import scale; print(scale.mass())       prints 2
tests/test_scale.py       import scale; … scale.mass()            pytest: ModuleNotFoundError: No module named 'scale'
```

```python
p = project(".", script_dirs=["trials/first", "trials/second"])
calls(p).that().reside_in("trials/second/**").should().not_call("scale.mass").rule(id="second/no-mass", because="x")
calls(p).that().reside_in("tests/**").should().not_call("scale.mass").rule(id="tests/no-mass", because="x")
```

Four findings, two for each rule:

```
  Rule: second/no-mass — calls that reside in 'trials/second/**' should not call 'scale.mass'
  this rule's target not_call("scale.mass") names nothing: `scale` binds no `mass`
  Fix: Correct the name: `scale` has `weight`. No waiver applies to this.

  Rule: second/no-mass — calls that reside in 'trials/second/**' should not call 'scale.mass'
  `scale.mass()` calls `scale.mass`, which the rule forbids
  trials/second/run.py:3 — scale.mass

  Rule: tests/no-mass — calls that reside in 'tests/**' should not call 'scale.mass'
  this rule's target not_call("scale.mass") names nothing: `scale` binds no `mass`

  Rule: tests/no-mass — calls that reside in 'tests/**' should not call 'scale.mass'
  `scale.mass()` calls `scale.mass`, which the rule forbids
  tests/test_scale.py:5 — scale.mass
```

Two things are seen:

1. **One rule says the target names nothing and finds a call of it.** The target is read by `trials/first/scale.py`
   alone ("`scale` has `weight`"), though `trials/second/scale.py` binds `mass`; the call in `trials/second/run.py` is
   read by its own folder's module, which is what Python does there. The advice, to correct the name to `weight`,
   would make the rule about another function. [Bug 0744](./fixed/0744-eess-py-says-a-dead-target-by-one-order-of-the-roots.md)
   was this shape for a module's name: a dead target said by one order of the roots.
2. **The test's call is found as `scale.mass`, as settled.** Both script folders are roots of every file by the
   author's own statement (`Root(path='trials/first', reason='given: a folder scripts are run from (script_dirs)')`, and
   the same for the second), so the test is judged as if `scale` were on its path, where pytest finds none. Of the two
   modules it is given the second folder's, with no word that another root holds one of the name.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0 pytest
mkdir -p trials/first trials/second tests
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
printf 'def weight():\n    return 1\n' > trials/first/scale.py
printf 'import scale\n\nprint(scale.weight())\n' > trials/first/run.py
printf 'def mass():\n    return 2\n' > trials/second/scale.py
printf 'import scale\n\nprint(scale.mass())\n' > trials/second/run.py
printf 'import scale\n\n\ndef test_scale():\n    assert scale.mass() == 2\n' > tests/test_scale.py
cat > rules.py <<'EOF2'
from eess_py import calls, project

p = project(".", script_dirs=["trials/first", "trials/second"])
RULES = [
    calls(p).that().reside_in("trials/second/**").should().not_call("scale.mass")
    .rule(id="second/no-mass", because="x"),
    calls(p).that().reside_in("tests/**").should().not_call("scale.mass")
    .rule(id="tests/no-mass", because="x"),
]
EOF
.venv/bin/eess check rules.py --format terminal    # 4 violations, exit 1
python3 trials/first/run.py; python3 trials/second/run.py    # 1, then 2
.venv/bin/python -m pytest -q tests                # ModuleNotFoundError: No module named 'scale'
```

## Root cause

Not read. What the output shows is that the rule's target and the calls it judges are not read by the same module
where two roots hold one of the name, and that a file outside both script folders is given one of the two as certain.

## Fix

Not designed. What the author can state about which folders are on whose path is
[proposal 038](../proposals/038-py-the-rule-file-says-which-folders-are-on-the-path-of-which-files.md); what a target
means where the roots disagree is this bug's.

## Verification

- [ ] The cause is read and written here.
- [ ] Red test written first: over the project above, a rule's target is not said to name nothing while a call of it is found; red today.
- [ ] What `tests/test_scale.py`'s call is said to be is decided by running Python and pytest, and the finding says that.

Deferred: none
