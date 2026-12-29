# Bug 1082: a call that turns on the roots is said to come from one of the two modules

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (from PyPI, Python 3.13), on an invented project. The cause is read from the code, not traced in a run.
- **Severity:** Low. No verdict is wrong: the finding is red and nothing suppresses it. The author is told as settled what holds under one order of the roots only, and a remedy ("correct the name") that would change nothing. It is [bug 0927](./fixed/0927-the-reason-under-one-order-of-the-roots-is-said-as-if-it-held-under-all.md) again, in the rules that ask what a name means.
- **Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28; verified here on an invented project
- **Reported:** 2026-12-28

## Symptom

The project of [bug 1080](./fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md): two roots, `.` and `jobs`,
hold a module `catalog` (the package `catalog/`, and the script `jobs/catalog.py`). One cause, two rules, two accounts:

```
  Rule: tests/no-database — modules that reside in 'tests/**' should not import modules named 'sqlite3'
  what `from catalog import titles` imports is not known: it is `catalog/titles.py` or `jobs/catalog.py` (which binds no `titles`), by which root comes first
  Fix: Give the modules names of their own, or judge the files of one root at a time: …

  Rule: tests/print-nothing — calls that reside in 'tests/**' should not call 'print'
  what `titles.of()` calls is not known: it comes from `catalog.titles`, and `catalog` is `jobs/catalog.py`, which binds no `titles` that can be read
  Fix: Correct the name, or import it from the module that defines it. No waiver applies to this.
```

The first is true. The second says that `catalog` is the script, which it is where `jobs` comes first and is not where
`.` does; there `titles.of` is the function of `catalog/titles.py`. Its `Fix:` asks the author to correct a name that is
right. In the trial 135 findings read the second way.

## Reproduction

The commands of [bug 1080](./fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md). The second finding is
the one above.

## Root cause

By reading. A name is asked under each order of the roots (`Meant::judge`,
`native/crates/eess-py-native/src/names/meant.rs:177`). Where every order is certain of one answer it is given; where
some orders are certain that the name is one of those asked and others are not, the words are "which module it comes
from turns on which root comes first". Where no order names one of those asked and some order does not know, the
reasons of the orders that do not know are collected and the least by its words is said
(`native/crates/eess-py-native/src/names/meant.rs:205`): one order's reason, as if it held under all. Here the order
with `.` first knows the call (it is `catalog.titles.of`, not `print`) and the order with `jobs` first does not; the
second's reason is written whole, by `Modules::lacks` (`native/crates/eess-py-native/src/modules.rs:854`), which is
given one order and says "`catalog` is `jobs/catalog.py`" (`native/crates/eess-py-native/src/modules.rs:897`).

The import rules and the cycles were mended for this on 2026-12-23
([bug 0927](./fixed/0927-the-reason-under-one-order-of-the-roots-is-said-as-if-it-held-under-all.md)): where the orders
have reasons of their own, `turns_on_the_roots` says which file it is under each
(`native/crates/eess-py-native/src/imports.rs:1036`). The names' walk kept "the first by its words".

## Fix

Not built; the direction only. [Bug 0927](./fixed/0927-the-reason-under-one-order-of-the-roots-is-said-as-if-it-held-under-all.md)'s
way: where the orders of the roots do not agree on why a name is not known, or one knows it and another does not, the
finding says that it turns on which root comes first and which file the module is under each, in the words the import
rules already use, with their remedy. One reason that holds under every order is still said as it is. The reference
evaluator says the same, and the recorded cases whose words move are re-recorded by their oracle.

## Verification

- [ ] Red test written first: a rule of `calls` over the project above says both files and "by which root comes first", and does not say "`catalog` is `jobs/catalog.py`"; red today.
- [ ] Whether a rule of `references` says the same is measured, and mended with it if it does.
- [ ] A sabotage row for the branch that tells one reason under every order from reasons that differ.

Deferred: none
