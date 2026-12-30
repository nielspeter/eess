# Bug 1243: an eess-ts finding on a function, a module or a call shows no code lines and no `Fix:`

## Status

- **State:** Draft. Reproduced through `eess-ts check`, on the terminal and in `--format json`, on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24). No red test is written.
- **Severity:** Medium. No verdict is wrong; the report promises what most of its findings do not have, and an agent is told to work from a field that is `null`.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

Line 4 of `src/domain/c.ts` is `export function late() { return eval('1') }`. The rule
`functions(p).should().notContain(call('eval'))` gives:

```
  late contains call to 'eval' at line 4
  src/domain/c.ts:4 — late
  Why: x
```

The same in eess-py, `calls(p).should().not_call("os.getenv")`:

```
  `os.getenv()` calls `os.getenv`, which the rule forbids
  app/domain/a.py:5 — os.getenv

    2 | import os
    3 |
    4 | def read():
  > 5 |     os.getenv("X")
    6 |     return db.X
  Why: x
  Fix: Remove the call, or move what needs it to a module the rule does not select.
```

In JSON, `codeFrame` and `suggestion`, where the author's `.rule()` gives no `suggestion`:

| the finding is of                                                                                   | `codeFrame` | `suggestion` |
| --------------------------------------------------------------------------------------------------- | ----------- | ------------ |
| `functions()`: `notContain`, `contain`, `haveNameMatching`                                          | `null`      | `null`       |
| `modules()`: `notImportFrom`, `onlyImportFrom`, `notContain`, `beImported`, `haveNoUnusedExports`   | `null`      | `null`       |
| `calls()`: `notExist`                                                                               | `null`      | `null`       |
| `layeredArchitecture()`, a preset                                                                   | `null`      | its own      |
| `classes()`: `notContain`, `contain`, `haveNameMatching`; `modules()`: `notExist`, `resideInFolder` | there       | `null`       |

Two pages say otherwise:

- `docs/violation-reporting.md:3` says every violation has code frames, and lists "Code frame" without a condition. Its example is a finding of a class, which has one;
- the block that `eess-ts explain --format agent` writes for a project's `CLAUDE.md` says: "read the `violations` array, and fix each one using its `suggestion`".

## Root cause

- **The code lines.** Which findings are framed is a list of conditions: "A finding on a class or a catch block shows its source; one on a
  module does not" (`native/crates/eess-ts-native/src/eval/judge.rs:1512`), four conditions of a function's
  (`native/crates/eess-ts-native/src/fn_eval.rs:1019`), and the rest (`native/crates/eess-ts-native/src/eval_rest.rs:1019`). The native engine
  took the list over with the recorded answers; no record that decides it was found. eess-py frames every finding at a line (`native/crates/eess-py-native/src/judge.rs:566`).
- **The `Fix:`.** eess-ts passes on the author's `suggestion` and has none of its own. In eess-py a condition hands its own, and the author's
  replaces it (`native/crates/eess-py-native/src/judge.rs:560`).

## Fix

Not designed. The two halves are one change to an adopter, a finding that says more, and may be built apart:

- frame every finding that has a file and a line. What it costs in time and in the length of a report is to be measured on a large project,
  and [proposal 043](../proposals/043-the-terminal-report-says-a-rules-sentence-once.md) weighs the length from the other side;
- a default `suggestion` for each condition, in one sentence, the author's in its place where there is one.

The recorded answers of stock change with it: each is a decided answer with this record named (`native/conformance/SCHEMA.md`). A
baseline does not hold either field, so no entry moves; that is to be shown, not assumed.

## Verification

- [ ] Red test written first, through `eess-ts check --format json`: each row of the table has both fields.
- [ ] A baseline written before the change matches after it.
- [ ] `docs/violation-reporting.md` says which findings have no code lines, if any are left.

Deferred: none
