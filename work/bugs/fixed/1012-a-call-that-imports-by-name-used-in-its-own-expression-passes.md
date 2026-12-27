# Bug 1012: a call that imports by name, used in its own expression, passes

## Status

- **State:** Fixed — 2026-12-27. What a function returns, an object holds or a parameter is given stays the stated limit (`docs/python.md`), pinned.
- **Severity:** High: a false pass on source as written. A forbidden call is not found, and nothing says that the rule could not judge it. Owed before the release.
- **Origin:** self-found · the review of pull request #470 (its S1), on the fix of [bug 1009](./1009-what-a-call-that-imports-by-name-returns-is-not-followed.md), which reads a name that is given such a call and left this pinned as not yet followed.
- **Reported:** 2026-12-27
- **Scope:** eess-py: `not_call`, `not_read` and what else asks what a name is, where what is taken is taken of the call itself.

## Symptom

```python
__import__("os").system("ls")
importlib.import_module("m").fetch("X")
f = importlib.import_module("m").fetch
f("X")
```

`calls(p).should().not_call("os.system")` passes over the first line, with no finding and no cause, and the same for the others
(the review's rows A3, A3b and A3c), on the base as on the head of pull request #470. Written with a name between, it is the
finding: `k = __import__("os")`, then `k.system("ls")`.

It is the common form. Over the 314 projects of the corpus, counted by the review with `grep`: 262 places in 47 projects, against
the 776 names in 56 projects that are given such a call.

| what is taken of the call                       | places |
| ----------------------------------------------- | ------ |
| `__import__("json").dumps` and `.loads`         | 59     |
| `__import__('os').system`                       | 31     |
| `__import__('setuptools').setup`                | 19     |
| `__import__('greenlet').getcurrent`             | 7      |
| `__import__('pkg_resources').declare_namespace` | 5      |

`__import__('os').system(…)` is what a rule `not_call("os.system")` is written to find.

## Root cause

A call and a read are facts only where what is called or read is a dotted name (`parts`): `k.system`. A call whose callee is what
another call returns (`__import__("os").system`) has no `parts`, and no rule of names asks anything of it. The module that the
inner call imports is known, written out, as [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7
has it for the import; what is taken of it is not joined to it.

## What would close it

What is taken of a call that imports a module by a name written out is a name of that module: `__import__("os").system` is
`os.system`, as `k.system` is after `k = __import__("os")`. It needs a fact for such a call or read (the inner call, and the names
taken of it) from the engine's parse and from CPython's `ast` in the oracle, and the question which function the inner callee is,
asked as the fix of [bug 1009](./1009-what-a-call-that-imports-by-name-returns-is-not-followed.md) asks it. It starts as a measurement: the count over the corpus of the places, what the reading finds
there, and whether any project goes from green to red for a doubt.

## Fix

What is taken of a call of a dotted name, in the call's own expression, is a dotted name of its own: `__import__("os").system` has
the parts `__import__()` and `system`, where `__import__()` stands for what the call returns. No scope binds that first name; what
it is given is the call, by the fact `held` that [bug 1009](./1009-what-a-call-that-imports-by-name-returns-is-not-followed.md)
made, with nothing else beside it. From there on nothing is new: which function the call is of and which module it writes is asked
in the one place that asks it for an import and for a name that is given the call, and the name is the module, as `k` is after
`k = __import__("os")`.

It is made where a dotted name's parts are made (`dotted_parts`, `native/crates/eess-py-native/src/facts.rs`; `dotted_parts` in the
oracle, by CPython's `ast`), for the two subjects that a rule asks a name of in an expression: a call (its callee, and a decorator
that is called with what it decorates) and a read. The call that something is taken of is told from the call around it, which
starts at the same place, by being the last of those that start there.

Of what a handler catches, a class's base, a decorator that a rule filters by and the call that makes a variable, the rules said
before that such an expression "is no name" or "is an expression", which is a cause and no pass; they say so still
(`Collector::name_at`). Giving those the name too lost that cause for every call that imports nothing (17 places of the corpus under
`haveDecorator`, `@Plugin("x").register()`), so it is not done: a doubt that is said is not traded for a silence.

So `__import__("os").system("ls")`, `importlib.import_module("m").fetch("X")`, `f = import_module("m").fetch` then `f("X")`, the
function under another name, and `__import__("os.path").getenv` (which is `os.getenv`) are each the finding; a module that is not
read is the cause it is for an import; a function of the file's own named `import_module` is nothing.

**The stated limit, pinned:** a module that a function returns (`made().fetch()`), that an object holds, or that a parameter is
given. What is taken of a call of anything but a dotted name (`f()().x`, `a[0]().x`) is no name, as before.

The recorder pairs Python's own run with the facts by where a call or a read ends too, for the call around and the call within
start at one place; without that Python's answer for the one was held against the other.

Measured over the 314 projects. By `ast`: 198 places in 41 projects take something of such a call with a written name (the review's 262 in 47 was a count by text). With seven rules, against the head before: 14 places gained in 4 projects, 3 of them a finding (`__import__("os").environ` under `notRead`, in one project's tests) and 11 a cause (a module that the call names and that is not installed here: `__import__('greenlet').getcurrent`); nothing lost; no rule of any project changes between pass, cause and finding. All 14 read. A read of what is taken of a call of a dotted name is now an element of its own, so `notRead` examines about 304,000 more reads over the corpus; calls were elements already.

## Verification

- [x] The count over the 314 projects, with ten places read: above.
- [x] Red first, through `.check()`: `packages/py/tests/test_held_module.py`, where the form pinned as silent by the fix of [bug 1009](./1009-what-a-call-that-imports-by-name-returns-is-not-followed.md) is turned.
- [x] By Python's own run, in the `calls` set's `runs` root: `runs/taken.py`, with its one limit listed.
- [x] The facts by CPython: `py-facts`, `inputs/taken_of_a_call.py`, on Python 3.12 to 3.15.
