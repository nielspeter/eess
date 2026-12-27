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

Of a decorator that a rule filters by and of what a handler catches, the rules said before that such an expression "is no name"
or "is an expression", which is a cause and no pass; they say so still (`Collector::name_at`). Giving those the name too lost
that cause for every call that imports nothing (17 places of the corpus under `haveDecorator`, `@Plugin("x").register()`), so it
is not done: a doubt that is said is not traded for a silence. A class's base and the call that makes a variable go through the
same place and are no name either; of those no rule says a cause: the class is no enumeration and the variable no declaration of
a type, so `haveTypeHints` asks for a hint, a finding where the statement form passes
([bug 1059](../1059-a-type-declared-by-a-call-taken-of-a-call-that-imports-is-asked-for-a-type-hint.md)).

So `__import__("os").system("ls")`, `importlib.import_module("m").fetch("X")`, `f = import_module("m").fetch` then `f("X")`, the
function under another name, and `__import__("os.path").getenv` (which is `os.getenv`) are each the finding; a module that is not
read is the cause it is for an import; a function of the file's own named `import_module` is nothing.

**The stated limit, pinned:** a module that a function returns (`made().fetch()`), that an object holds, or that a parameter is
given. What is taken of a call of anything but a dotted name (`f()().x`, `a[0]().x`) is no name, as before.

The recorder pairs Python's own run with the facts by where a call or a read ends too, for the call around and the call within
start at one place; without that Python's answer for the one was held against the other.

Measured over the 314 projects. By `ast`: 198 places in 41 projects take something of such a call with a written name (the review's 262 in 47 was a count by text). With seven rules, against the head before: 14 places gained in 4 projects, 3 of them a finding (`__import__("os").environ` under `notRead`, in one project's tests) and 11 a cause (a module that the call names and that is not installed here: `__import__('greenlet').getcurrent`); nothing lost; no rule of any project changes between pass, cause and finding. All 14 read. A read of what is taken of a call of a dotted name is now an element of its own, so `notRead` examines about 304,000 more reads over the corpus; calls were elements already.

## What the review of pull request #473 found, and the answers

**A decorator written without a call of its own was silent** (`@__import__("functools").cache`,
`@importlib.import_module("m").fetch`). The call that Python makes of such a decorator has no place of its own in the source: it
was recorded where the call within starts and after it, so "of the calls that start at one place, the one within, the last" chose
the decorator's own call, a call that holds itself. It is around the call it is taken of, so it is recorded first, in the engine
(`Collector::function`, `Collector::class`) and by CPython's `ast` in the oracle; the rule "the last" is unchanged. The recorder
of Python's own run now pairs a decorator's call by both ends as it does every other (Python makes it over the decorator's
expression, on 3.12 to 3.15), and stops where the facts and the tree disagree on how many start at a place, or where Python
called or read something asked for at a place that no fact ends at: nothing is asked by where it starts alone any more.

**Any `*` import that is not read through silenced the call beside it** (`from os import *`, one of a module that is not
installed, one of a module of the project whose `__all__` is put together): `__import__("os").getenv()`, and `k.getenv()` after
`k = __import__("os")`, with no finding and no cause, where `open("f")` in the same file is the cause "a `*` import may bind
`open`". The place that asks which function a call is of (`imports::held_import`) answered "for certain, or nothing". It now says
what the names walk told it: where the function is not known (`Names::Open`), the name is the module in doubt, by the same reason,
once for each of the two ways such a function reads what it is given (`import_module("a.b")` returns `a.b`, `__import__("a.b")`
returns `a`). The doubt is a way of the name like any other, so it is said only where what the rule asks for is what would be taken
of that module. A `*` import of a module of the project that is read and binds no `__import__` is the finding, as before.

**A call that writes the module's name and not the rest was silent** (`import_module(".m", __package__).fetch()`,
`__import__("os.path", fromlist=["*"]).join()`, a `fromlist` held in a variable), where the rules of imports say of the same call
that what it imports is not known ([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3).
The same place now says so: what is taken of what the call returns, or of a name that is given it, is not known, whatever the rule
asks for, as for a module of the project that is not read. The name read alone is no doubt under a rule that asks for no module:
it is a module, whichever. Under a rule that asks for a module (`notRead("pkg.m")`) which module it is is what is asked, and the
read is the doubt (the second look at that pull request). `__import__("os", fromlist=names)`, of a name with no dot, returns `os`
whatever the list holds: the fact says the module with what is taken of it not written (`ByName::Of`), so the name is the module
and a rule of imports still says that what the call imports is not known.

The same doubt in the rules of imports themselves is not built here:
[bug 1058](../1058-a-rule-of-imports-passes-over-a-call-that-imports-by-name-beside-a-star-import.md). Found and recorded beside:
[bug 1060](../1060-what-is-taken-of-a-named-expression-that-imports-by-name-passes.md) (what is taken of a `:=`) and
[bug 1061](../1061-an-annotation-taken-of-a-call-that-imports-typing-is-not-read-as-any.md) (an annotation under `refuse_any`).

Measured over the 314 projects, seven rules, against the head before: 7 causes more, all in one file of one project under
`notRead` (seven names that are each given `__import__` with a `fromlist` that is a text and no list, and one thing taken of each);
no finding gained or lost; no rule of any project changes between pass, cause and finding. A first measurement, which said the
doubt of the name read alone too, had 19: the 12 of the bare name are gone. After the second look 5 are left: two of the seven
names are given `__import__` of a name with no dot, which is that module. The doubt of a `*` import adds nothing there: the
four places of the corpus in a file with a `*` import are beside one of a module of the project that is read.

## Verification

- [x] The count over the 314 projects, with ten places read: above.
- [x] Red first, through `.check()`: `packages/py/tests/test_held_module.py`, where the form pinned as silent by the fix of [bug 1009](./1009-what-a-call-that-imports-by-name-returns-is-not-followed.md) is turned.
- [x] By Python's own run, in the `calls` set's `runs` root: `runs/taken.py`, with its one limit listed.
- [x] The facts by CPython: `py-facts`, `inputs/taken_of_a_call.py`, on Python 3.12 to 3.15.
- [x] The review's three: red first through `.check()` on a wheel of the head before (14 of the new tests of `packages/py/tests/test_held_module.py` fail there); a bare decorator in `runs/taken.py` and the `*` import in `runs/taken_past_a_star.py`, which Python itself runs; the other `*` imports in the root `broken` and the call that does not write the rest in the root `unwritten`; a sabotage row for each branch.
