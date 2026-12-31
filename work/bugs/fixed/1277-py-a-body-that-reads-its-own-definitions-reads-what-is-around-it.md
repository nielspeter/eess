# Bug 1277: py: a body that reads what it defines is said to read what is around it

## Status

- **State:** Fixed — what a body defines is compared by the whole of its name, and what is taken of it by that and more; never by what the name begins with
- **Severity:** High — a false red under the commonest rule of `not_read`, "nobody uses this old function any more", which nothing in the project can mend. Not released: made by
  [bug 1233](./1233-py-a-base-in-a-classs-body-is-read-as-the-modules-class.md)'s fix, after eess-py 1.1.3.
- **Origin:** met · 2026-12-30, broad rules over two real Python projects, on the candidate: 178, 183 and 26 such findings
- **Reported:** 2026-12-30

## Symptom

```python
# app/c.py
def deco(f):
    def wrapped():
        return f()

    return wrapped
```

`references(p).should().not_read("app.c.deco")` is red at `return wrapped`: "`wrapped` uses `app.c.deco`". Nobody reads `deco` there. The same with `class Outer`, whose body defines `Inner` and reads it: `not_read("app.c.Outer")` reports
`kept = Inner`. Both are green on eess-py 1.1.3.

## Root cause

[Bug 1233](./1233-py-a-base-in-a-classs-body-is-read-as-the-modules-class.md) gave what a body defines its name, `app.c.Outer.Inner` and `app.c.deco.<locals>.wrapped`. `not_read` finds what is taken of a name too (`os.environ.get` reads `os.environ`), and so
compares each beginning of a name. A name that is written out names each of its beginnings. One that a body defines is written `Inner` there, and what is around it is only where it stands.

The recorder's evaluator had the same fault and agreed. Python's own run of the recorded projects, which tells each read by identity, was never asked of a name with such a body; and it did not see what a class's body reads, for that runs while
the module is loaded, before the run knew what it was looking for.

## Fix

The beginnings that count of a name that a body defines are those from its own name on: `app.c.Outer.Inner`, and `app.c.Outer.Inner.limit` where `Inner.limit` is read. `Outer.Inner` written out names `Outer` as before, in its own methods too, and an import in
a body is no definition and is unchanged. The engine has it on the name's node (`To::OfItsBody`, `native/crates/eess-py-native/src/names/ways.rs`), the evaluator as a mark in the name (`native/conformance/record/py/names.py`).

Every place that asks by a name was asked, over one file with all the shapes:

| asked by                                              | what is compared               | 1.1.3                                                         | before this fix                                              | now                                                           |
| ----------------------------------------------------- | ------------------------------ | ------------------------------------------------------------- | ------------------------------------------------------------ | ------------------------------------------------------------- |
| `not_read("…deco")`, whose body returns its `wrapped` | each beginning                 | green                                                         | **red, wrongly**                                             | green                                                         |
| `not_read("…Outer")`, whose body reads its `Inner`    | each beginning                 | where `Outer` is written                                      | **there, and in its body**                                   | where `Outer` is written                                      |
| `not_read("…Outer.Inner")`                            | each beginning                 | where `Outer.Inner` is written, and **not in `Outer`'s body** | there, in the body, **and in `Inner`'s own**                 | where `Outer.Inner` or, in `Outer`'s body, `Inner` is written |
| `not_read("…Outer.Inner.limit")`                      | each beginning                 | `Outer.Inner.limit` alone                                     | `Inner.limit` in the body too                                | the same: right                                               |
| `not_read("…Outer.Inner.Deep")`                       | each beginning                 | nothing                                                       | `Deep` in `Inner`'s body, `Inner.Deep` in `Outer`'s          | the same: right                                               |
| `not_call`, and the filter `call`                     | the whole name                 | not in the body                                               | `Inner()` in the body calls `…Outer.Inner`, and not `…Outer` | the same: right                                               |
| `have_decorator`                                      | the whole name                 | not in the body                                               | `@helper` in the body is `…Outer.helper`, and not `…Outer`   | the same: right                                               |
| `not_import`, `only_import`                           | a module's name                |                                                               | a definition is no module                                    | the same                                                      |
| `catch_broadly`, `have_type_hints()`                  | the whole name                 |                                                               |                                                              | the same                                                      |
| `.excluding(…)`, a comment's waiver, the baseline     | the finding's own text or rule |                                                               | no name is followed                                          | the same                                                      |

**What it leaves as it was.** `not_read("app.c")`, a module of the project's own, finds each read of the module's own names in the module itself, as in 1.1.3.

## Verification

- [x] Red test written first: the module `bodies.py` of the recorded set `calls`, asked of Python before anything was mended. With Python told to say what a class's body reads too, it named eleven reads as wrong and no other of the set.
- [x] A recorded rule for each shape, its verdict written by hand: `deco` and `wrapped`, a function that its own body names, `Outer` and `Inner`, `Inner.limit`, `Outer.Inner` written out, two bodies down, a function within a method, a definition under a condition, and
      `not_call`, `call` and `have_decorator` on the same names.
- [x] The projects made at random have such definitions, one to three deep, in every project (`native/conformance/record/py/random_names.py`), each run by Python; and a law that asks no evaluator: a definition that nobody names is green under `not_read` of its name.
- [x] A sabotage row for each branch that decides (`own: …` in `native/crates/eess-py-native/tests/sabotage.py`).

Deferred: none
