# Bug 1093: the `Fix:` of an import of a folder that holds no Python says to leave it out of the roots

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project, 2026-12-28; the words read at the sources. No red test written.
- **Severity:** Low. Words only: the finding is right, red and unsuppressable. Half of its `Fix:` names what no option does, as the `Fix:` of [bug 1081](./fixed/1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md) did.
- **Origin:** self-found · while fixing [bug 1080](./fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md) and [bug 1081](./fixed/1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md): the same words on another path, in a file that fix stayed out of
- **Reported:** 2026-12-28

## Symptom

A folder of the project that holds no Python, under a root, with the name of a module a file imports:

```
app/main.py        import reports
reports/q3.csv
```

```
  what `import reports` imports is not known: `reports` is only the folder `reports`, which holds no Python, so a package of that name is not installed
  app/main.py:1 — app.main
  Fix: Install it where the rules run, or leave the folder out of the roots. No waiver applies to this.
```

"Leave the folder out of the roots": the folder is no root. It lies under one (the project's folder here), and nothing in
a rule file takes a folder out from under a root, nor a root away. What the author can do is not said: give the folder
another name, or move it out from under the root.

## Reproduction

In a new folder, with eess-py installed in its environment:

```bash
mkdir -p app reports
printf 'import reports\n' > app/main.py
printf 'q3\n' > reports/q3.csv
cat > rules.py <<'RULES'
from eess_py import modules, modules_named, project

RULES = [
    modules(project(".")).that().reside_in("app/**").should().not_import(modules_named("sqlite3"))
    .rule(id="app/no-database", because="the app uses no database"),
]
RULES
.venv/bin/eess check rules.py
```

One finding, exit 1, with the `Fix:` above.

## Root cause

The words are written once, whatever holds the folder (`native/crates/eess-py-native/src/modules.rs:1144`), and the
evaluator of the recorded cases writes the same (`native/conformance/record/py/rules.py:1729`).

## Fix

Not built; the direction only. Say what can be done: install the package the name means, or give the folder a name that
no import has, or keep it where no root holds it. Where the root that holds it is one the host says how to take away
(`remedy` of a root, [bug 1081](./fixed/1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md)),
that may be said as it is of an import that turns on two roots. The recorded cases whose words move are recorded again by
their oracle.

## Verification

- [ ] Red test written first: the `Fix:` of the finding above names nothing that no option gives; red today.
- [ ] The recorded cases whose words move are re-recorded by their oracle, none by hand.

Deferred: none
