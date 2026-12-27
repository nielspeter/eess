# Bug 1012: a call that imports by name, used in its own expression, passes

## Status

- **State:** Draft. Measured by the review of pull request #470; it starts as a measurement of the reading.
- **Severity:** High: a false pass on source as written. A forbidden call is not found, and nothing says that the rule could not judge it. Owed before the release.
- **Origin:** self-found · the review of pull request #470 (its S1), on the fix of [bug 1009](./fixed/1009-what-a-call-that-imports-by-name-returns-is-not-followed.md), which reads a name that is given such a call and left this pinned as not yet followed.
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
inner call imports is known, written out, as [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7
has it for the import; what is taken of it is not joined to it.

## What would close it

What is taken of a call that imports a module by a name written out is a name of that module: `__import__("os").system` is
`os.system`, as `k.system` is after `k = __import__("os")`. It needs a fact for such a call or read (the inner call, and the names
taken of it) from the engine's parse and from CPython's `ast` in the oracle, and the question which function the inner callee is,
asked as the fix of [bug 1009](./fixed/1009-what-a-call-that-imports-by-name-returns-is-not-followed.md) asks it. It starts as a measurement: the count over the corpus of the places, what the reading finds
there, and whether any project goes from green to red for a doubt.

## Verification

- [ ] The count over the 314 projects, with ten places read
- [ ] Red first, through `.check()`: the three forms above, each the finding
- [ ] By Python's own run, in the `calls` set's `runs` root
