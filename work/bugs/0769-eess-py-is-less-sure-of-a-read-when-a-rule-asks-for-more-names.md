# Bug 0769: eess-py is less sure of a read when a rule asks for more names

## Status

- **State:** Draft
- **Severity:** Low. A rule of several names gives a cause where a rule of one of them finds the read for certain. A cause fails the build too, so this is no false green, but it breaks the law that a rule of several names finds what each of them finds.
- **Origin:** self-found · the enforcement review's second re-check of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93
- **Reported:** 2026-12-18

## Symptom

`references(project()).should().notRead("n.a")` finds `a.getenv` on line 12 of `p/__init__.py` for certain ("`a.getenv` uses `n.a`").
`notRead("n.a", "p.a.getenv")` gives a cause at the same read instead: "what `a.getenv` uses is not known: `a` is imported, and
assigned too". So does a rule of five names that holds both. The review met three such reads in 10,800 rules over 5,400 random
projects: line 12 of `p/__init__.py` here, and lines 14 and 18 of `n.py` in a second project. The engine as task 93 was first built (before the fixes of its reviews) answers the same way.

## Reproduction

The project below, with `notRead("n.a")` and then with `notRead("n.a", "p.a.getenv")`. The first finds line 12 of `p/__init__.py` for
certain, and the second gives a cause there.

`p/__init__.py`:

```python
import sys
FLAG = sys.version_info > (3,)
try:
    from p.getenv import a
except Exception: pass
if FLAG:
    try:
        a: object = fn
    except Exception: pass
else:
    try:
        a = a.getenv
    except Exception: pass
```

`p/getenv.py`:

```python
import sys
FLAG = sys.version_info > (3,)
__all__ = ["a", "getenv"]
try:
    import n
except Exception: pass
def __getattr__(z):
    import os
    if z == "getenv": return os.getenv
    raise AttributeError(z)
try:
    a = None
except Exception: pass
if FLAG:
    try:
        (fn := b)
    except Exception: pass
try:
    b("A")
except Exception: pass
try:
    a("A")
except Exception: pass
```

`p/b.py`:

```python
import sys
FLAG = sys.version_info > (3,)
try:
    a.fn("A")
except Exception: pass
from u import b as o
try:
    from json import dumps as o
except Exception: pass
def f1():
    try:
        import n as b
    except Exception: pass
    try:
        a.fn("A")
    except Exception: pass
    try:
        u.b("A")
    except Exception: pass
    def g():
        try:
            fn("A")
        except Exception: pass
    g()
try:
    f1()
except Exception: pass
def o(*z): return None
b = a
try:
    b.getenv("A")
except Exception: pass
```

`n.py`:

```python
import sys
FLAG = sys.version_info > (3,)
if FLAG:
    try:
        from p.getenv import *
    except Exception: pass
else:
    try:
        (o := p.o)
    except Exception: pass
b = o
__all__ = ["a"] + ["b"]
try:
    o("A")
except Exception: pass
try:
    fn.o("A")
except Exception: pass
```

`u.py`:

```python
import sys
def fn(*z): return None
FLAG = sys.version_info > (3,)
try:
    fn, b = a, p.getenv.a
except Exception: pass
def f2():
    try:
        from p import o as b
    except Exception: pass
    try:
        fn.getenv("A")
    except Exception: pass
    try:
        p.b.a("A")
    except Exception: pass
try:
    f2()
except Exception: pass
def f3():
    try:
        del fn
    except Exception: pass
    try:
        b("A")
    except Exception: pass
    try:
        fn("A")
    except Exception: pass
try:
    f3()
except Exception: pass
try:
    from n import a as a
except Exception: pass
try:
    o.b.a("A")
except Exception: pass
try:
    b("A")
except Exception: pass
```

## Root cause

Not read yet. The review guesses that the goals keep the first way a name comes by (`or_insert` in `Goal::names`,
`native/crates/eess-py-native/src/names/sought.rs`): `n.a` comes doubted by way of `p.a.getenv` before it comes for certain.

## Fix

Not designed.

## Verification

- [ ] Red test written first: the project above as a case, and the law of several names (`tests/rule_laws.rs`) red on it
- [ ] The review's 5,400 random projects: no read that a rule of one name finds for certain is a cause under a rule of several names
