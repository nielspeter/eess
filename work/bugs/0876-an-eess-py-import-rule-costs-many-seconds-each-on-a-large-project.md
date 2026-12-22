# Bug 0876: an eess-py import rule costs many seconds each on a large project

## Status

- **State:** Draft. Measured; not diagnosed.
- **Severity:** Medium: a cost, never a verdict. On Django each import rule takes 16 s of CPU, so a file of ten takes close to
  three minutes, on a handle that has read the project already.
- **Origin:** self-found. [Spike 0875](../spikes/0875-what-a-hand-written-python-predicate-receives.md), which looked for
  the cost of an engine rule to compare a hand-written one with.
- **Reported:** 2026-12-22

## Symptom

One rule over every module, `modules(p).should().not_import(modules_named("sqlite3"))`, asked again of one handle, and then
of another name (`json`), in the project's own environment (CPython 3.12), on the wheel of `eess-py` at 2cad1371 (quick
profile, linux-x64, 12 cores), with the machine's load as each project began:

| project                       | modules | load     | first rule, CPU | the same again | another name |
| ----------------------------- | ------- | -------- | --------------- | -------------- | ------------ |
| Django                        | 2,921   | 26       | 37.4 s          | 15.9 s         | 16.6 s       |
| pydantic                      | 462     | 19       | 10.8 s          | 5.1 s          | 4.4 s        |
| fastapi (not its environment) | 1,233   | 16 to 45 | 3.4 s           | 2.5 s          | not asked    |

An earlier round at a load between 16 and 45 gave 40.2 and 18.0 s for Django, and 12.6 and 6.5 s for pydantic.

A rule that resolves nothing (`functions(p).that().are_public().should().not_have_type_hints()`) takes 0.15 s on the same
Django, read already.

## Reproduction

```python
p = project(".")
for _ in range(3):
    started = time.process_time()
    modules(p).should().not_import(modules_named("sqlite3")).violations()
    print(time.process_time() - started)
```

## Root cause

Not diagnosed. The cost does not follow the number of modules: pydantic has a third of fastapi's and takes three times as
long, so what its imports reach (compiled packages, its environment) is a likelier measure. A later rule still pays over
40% of the first, though the project's runs are kept in the held read
([spike 0800](../spikes/0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md)), which halved the cost of a
workspace of 97 files. What a later rule does again is the first question.

## Fix

Not designed. It starts as a time-boxed spike: a profile of a later rule on Django and on pydantic, and the counts of what
is resolved twice.

## Verification

- [ ] The table above measured again, with the same findings before and after, and the kept-handle law of
      `random_rules.py` green.
