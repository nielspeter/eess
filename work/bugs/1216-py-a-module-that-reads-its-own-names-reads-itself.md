# Bug 1216: py: `not_read` of a module of the project's own is red in that module, at each read of its own names

## Status

- **State:** Draft. Confirmed by a run; what a rule that names a module asks of the module itself is not decided.
- **Severity:** Low — a red that a reader of the rule does not expect, and none is missed; as in eess-py 1.1.3, so nothing moved.
- **Origin:** met · 2026-12-30, the table of every place that asks by a name, of [bug 1277](./fixed/1277-py-a-body-that-reads-its-own-definitions-reads-what-is-around-it.md)
- **Reported:** 2026-12-30

## Symptom

```python
def old():
    ...


kept = old  # app/c.py:5, `old` uses `app.c`, which the rule forbids
```

`references(p).should().not_read("app.c")` reports line 5 of `app/c.py`, beside each read in another module (`app.c.old`, `c.old`, and `old` after `from app.c import old`). `not_read("app")` reports the same lines.

Run on eess-py 1.1.3. A longer module of that kind and a user of it were asked on 1.1.3 and on the engine with the fix of [bug 1277](./fixed/1277-py-a-body-that-reads-its-own-definitions-reads-what-is-around-it.md): seven findings, the same seven lines on both, four of them in the module itself.

## Root cause

What a module defines has the name `app.c.old`, also where the module itself reads it, and `not_read` compares each beginning of a name. The reader in `app/c.py` wrote `old`, and named no module. That is the same kind of read as
[bug 1277](./fixed/1277-py-a-body-that-reads-its-own-definitions-reads-what-is-around-it.md)'s, one scope further out.

## To decide

What the rule asks. "Nobody uses this module any more" means nobody else, and then the module's own reads are noise. A fix takes findings away from a rule that is red today, so it needs its own decision and changeset; it is not for the release that 1277 is in.
Until then a rule leaves the module out: `.that().do_not_reside_in("app/c.py")`.

## Verification

- [ ] Decide it, with a recorded rule for a module and one for a package.
