# Bug 0876: an eess-py import rule costs many seconds each on a large project

## Status

- **State:** Fixed — 2026-12-22, on `eess-py-import-cost`. Diagnosed by
  [spike 0895](../../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md).
- **Severity:** Medium: a cost, never a verdict. On Django each import rule takes 16 s of CPU, so a file of ten takes close to
  three minutes, on a handle that has read the project already.
- **Origin:** self-found, by the spike of what a hand-written Python predicate receives (on the branch `eess-py-predicates`),
  which looked for the cost of an engine rule to compare a hand-written one with.
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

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

For every import, the engine asked whether the module that writes it may set its own `__package__`, and for every name taken of
a module, whether that module may give itself names that nothing in it writes (`globals()`, `exec`, `sys.modules`, …). Both are
`defined::may_add`, which looked at every read the module has and made eleven strings for each, every time it was asked. The
answer turns on the module's text alone, and nothing kept it, within a rule or between two:

| of one later rule           | Django     | pydantic  | fastapi   |
| --------------------------- | ---------- | --------- | --------- |
| times it was asked          | 37,331     | 10,262    | 8,626     |
| of so many modules          | 2,257      | 448       | 1,046     |
| reads looked at             | 15,224,745 | 6,249,914 | 1,818,007 |
| its share of the rule's CPU | 88%        | 92%       | 83%       |

So the cost was the imports times the reads of the file that writes them, about a microsecond each. pydantic has fewer modules
than fastapi and more reads in each (609 looked at for each question, against 211), and neither what the imports reach nor the
environment is the measure. The runs [spike 0800](../../spikes/0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md)
keeps were kept: this was never among what they keep. The question is asked of every import since
[bug 0846](./0846-a-package-a-module-sets-through-its-globals-is-not-read.md)'s fix (6b9c3722, 2026-12-19), a day after that
spike measured.

A first rule also parsed each file of the project twice: `project::load` did not hand the facts it had read to the read that
keeps them for whoever asks what an import reaches (6% of the first rule on Django).

## Fix

- Whether a module may give itself names is worked out once, as its text is read, and is a field of its facts
  (`Facts::may_add`); `may_add` looks it up. It is kept by what keeps the facts, the file's path and Python's version in the
  project's read, and goes when they go.
- `project::load` hands each file's facts to the read it read them through.

Nothing else is kept between two rules, and nothing outlives the disk's state it was read from. What is left is recorded:
[bug 0896](../0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md) (a text parsed again for each name asked of it, a
first rule's) and [bug 0897](../0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md) (what each import names,
a later rule's).

## Verification

- [x] The table above measured again on `eess-py` at ed6d5915, the engine before and after in turn, at a load of 22 to 30 on 12
      cores, each project in its own environment:

      | project  | first rule, before | after         | a later rule, before | after          |
      | -------- | ------------------ | ------------- | -------------------- | -------------- |
      | Django   | 44.2 to 44.5 s     | 9.4 to 9.5 s  | 17.7 to 18.1 s       | 1.4 to 1.5 s   |
      | pydantic | 14.1 to 14.7 s     | 2.2 to 2.5 s  | 6.1 to 6.8 s         | 0.33 to 0.40 s |
      | fastapi  | 4.4 to 4.5 s       | 1.4 to 1.6 s  | 2.7 to 2.9 s         | 0.38 to 0.44 s |

- [x] The same findings: the answers to four rules (`sqlite3`, again, `json`, `asyncio`) are byte for byte the same on all three.
- [x] Counted by a test, on one handle: the reads of two files are looked at twice by a first rule, once each, and never by the next two
      (`what_a_module_may_give_itself_is_worked_out_once_for_its_text_and_not_for_each_import`, `judge.rs`). Red with
      the scan back at each question, and red with each file parsed again: rows `read once:` of `tests/sabotage.py`, four of four
      red.
- [x] The crate's recorded cases, laws, runs and `tests/reads_once.rs` green, none of them changed.
- [x] The kept-handle law of `random_rules.py`: 0 differ over 240 projects (seed 203175932), 26,990 requests
      asked again, shuffled, on a kept handle, each answered as on a fresh one.
