# Bug 0897: each later eess-py rule works out again what every import names

## Status

- **State:** Draft. Measured; the design is [spike 0895](../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md)'s.
- **Severity:** Medium: a cost, never a verdict. 78% of a later import rule on Django (about 1.1 of 1.5 s of CPU), 66% on
  pydantic (0.25 of 0.37 s), 83% on fastapi (0.3 of 0.4 s), for each rule after the first.
- **Origin:** self-found. [Spike 0895](../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md), what is left once
  [bug 0876](./fixed/0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md) is fixed.
- **Reported:** 2026-12-22

## Symptom

Rules of the form `modules(p).should().not_import(modules_named(x))`, one after another on one handle, at ed6d5915 with
[bug 0876](./fixed/0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md)'s fix. Each works out what every
import names, though the project, its environment and its runs are the same:

| project  | imports worked out by each rule | CPU of a later rule |
| -------- | ------------------------------- | ------------------- |
| Django   | 19,427                          | 1.4 to 1.5 s        |
| pydantic | 6,774                           | 0.33 to 0.40 s      |
| fastapi  | 5,788                           | 0.38 to 0.44 s      |

Measured again 2026-12-26 by [spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), at cf772243, by timers in an example: a later import rule on Django 0.89 to 1.06 s, 0.70 to 0.74 s of it what the imports name (19,427 worked out again); a later cycle rule 1.5 s, 0.93 to 0.98 s of it the same (29,967).

## Root cause

`Modules::readings` is kept nowhere. What it asks of the disk, of the resolver and of each module's place is kept
(`Memo`, the resolver's own answers, the read), but the answer for one import is put together again for each rule. eess-ts
resolves a project's imports once and keeps them as its edges.

## Fix

Not built. The design: keep each import's readings in the run's `Memo`, by the file and the import's place in it. They go with
the runs, whose key holds the environment and the roots in their order, and with the read. The trap is an answer that read
something of the rule's own (`named_stdlib_modules`, the names it asks for) and is handed to another rule, a false green: the
function that works a reading out is to be given what has no such field, and the kept law of `random_rules.py` is to hold it.

## Verification

- [ ] A test counts the readings worked out by a second rule on one handle: none.
- [ ] The kept law of `random_rules.py` green, and red with a rule's own names left in a kept answer.
- [ ] What the memo weighs counted with the read.
- [ ] A second cycle rule on Django measured again: what is left of the 1.5 s is the graph of cycles built again for each condition, and whether it is kept is decided on that figure ([spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md)).
