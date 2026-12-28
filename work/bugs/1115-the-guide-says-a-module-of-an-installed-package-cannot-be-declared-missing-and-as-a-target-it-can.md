# Bug 1115: the guide says a module of an installed package cannot be declared missing, and as a target it can

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on an invented project; the page and the code read as they stand on `eess-py-next`, and the code compared with the release's.
- **Severity:** Low. Documentation: the page forbids what the engine takes, on purpose, and an adopter's rule rests on what the engine takes. **Nothing in the branch has changed the behaviour since the release** (below), so that rule does not break at the next one; the page is what is wrong.
- **Origin:** inbound · the trial of eess-py 1.0.0 on the first Python adopter, 2026-12-28 (29 rules written from its decision records, compared with another import checker over planted violations); reproduced here on an invented project
- **Reported:** 2026-12-28

## Symptom

A namespace that one installed distribution fills in part: `zope.interface` is installed, `zope.schema` is not and
never will be where the rules run. The rule forbids that one module:

```python
modules(p).that().reside_in("depot/**").should().not_import(modules_named("zope.schema"))
.rule(id="no-schema", because="one module describes the data")
.expect_missing("zope.schema")
```

On 1.0.0 it is judged, as an author wants: `from zope import schema`, `import zope.schema` and
`from zope.schema import fields` are each found, `from zope.interface import Interface` passes, and nothing is said of
the declaration. Without the declaration the same three are found and the rule also fails as one whose target "names
no module".

`docs/python.md:111` says: "**What cannot be declared.** Only a name whose first part nothing holds." And among the
declarations that are a finding of the rule: "it declares **what cannot be missing**: the name's first part is found"
(`docs/python.md:118`). By the page this declaration is a finding. A reader who follows the page does not write the
rule; a reader who has written it expects the next release to refuse it.

For a namespace that several distributions fill, this is the ordinary way to name one of them.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q --link-mode=copy --no-cache eess-py==1.0.0 zope.interface
mkdir depot && : > depot/__init__.py
printf 'from zope import schema\nimport zope.schema\nfrom zope.schema import fields\n' > depot/api.py
printf 'from zope.interface import Interface\n' > depot/wire.py
cat > rules.py <<'EOF'
from eess_py import modules, modules_named, project

p = project(".")
RULES = [
    modules(p).that().reside_in("depot/**").should().not_import(modules_named("zope.schema"))
    .rule(id="no-schema", because="one module describes the data")
    .expect_missing("zope.schema"),
]
EOF
.venv/bin/eess check rules.py --format terminal; echo "exit $?"     # three findings, all in depot/api.py; none of the rule itself
```

## Root cause

The page says of every declaration what holds for one of its two doors.

- **A declared import** is settled by its name only where the name's first part is held by nothing
  (`Modules::declarable`, `native/crates/eess-py-native/src/modules.rs:1773`, whose last arm answers "held" for a
  first part that is found). That is the page's sentence.
- **A declared target** of the rule is asked other questions, decided on 2026-12-27
  ([spike 1048](../spikes/1048-how-a-declaration-that-an-import-is-missing-is-judged.md), "A declared target"): whether
  the name is there, whether it lies under a package whose `__path__` moves or may, and whether the project bears it.
  A module that is not there, under a package whose path does not move, passes all three. So `zope.schema` may be
  declared as a target while `zope` is found.

`declarable` is the same text at the release and on `eess-py-next`, and the reading of a rule's plan
(`native/crates/eess-py-native/src/plan.rs`) is not among the files the branch has changed since the release. What the
branch has changed in the engine is how often it reads, not what a declaration means. This is by reading; no build of
the branch was run.

## Fix

Not written. The page says which names may be declared as a target of the rule (a module that is not there, also
under a package that is, unless that package's path moves) and which imports a declaration settles (those whose first
part nothing holds), each with the finding it gets otherwise. The case is pinned so that the next change to
declarations meets it: a recorded rule over a module of an installed namespace, declared missing.

## Verification

- [ ] `docs/python.md` tells the two doors apart, with this case as its example.
- [ ] A recorded rule (`native/conformance/cases/py-rules`) declares a module missing whose first part is installed, recorded by the oracle, or the record that already holds one is named here.

Deferred: none
