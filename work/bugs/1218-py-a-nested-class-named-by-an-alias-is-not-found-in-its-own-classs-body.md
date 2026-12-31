# Bug 1218: py: a rule that names a nested class by an alias does not find it where its own class's body reads it

## Status

- **State:** Draft. Confirmed by a run of the release 1.1.3 and of 1.4.0's engine: they answer alike.
- **Severity:** Low: a read that is missed, and nothing says so; only for a rule that names an alias of a class that stands in another class, and only in that class's own body. Not looked for in a corpus.
- **Origin:** met · 2026-12-31, a test for a sabotage row of [bug 1277](./fixed/1277-py-a-body-that-reads-its-own-definitions-reads-what-is-around-it.md)
- **Reported:** 2026-12-31

## Symptom

```python
# app/k.py
class Outer:
    class Inner: ...

    kept = Inner  # line 4


# app/n.py
from app.k import Outer

b = Outer.Inner
```

`references(p).should().not_read("app.n.b")` finds each read of the class in another module, by whatever name (`k.Outer.Inner`, `Outer.Inner`, `n.b`), and says nothing of line 4. `not_read("app.k.Outer.Inner")` finds line 4 since 1.4.0. For a class
that stands at the top of its module, `t = Top`, the read in the module itself is found by the alias too.

## Root cause

What a rule's name leads to is followed into a class as a class and a part of it, `app.k.Outer` and `Inner`. A read elsewhere is found by taking the part off its end. What a body defines is compared by the whole of its name, `app.k.Outer.Inner`, and the search
names that whole only where the thing before the part is a module (`native/crates/eess-py-native/src/names/sought.rs`, the `Node::Part` arm).

## Verification

- [ ] Red first, by both doors: `not_read("app.n.b")` over the two files is red at line 4 of `app/k.py`.
- [ ] A recorded rule in `native/conformance/cases/py-rules/calls`, and a row that reds it.
