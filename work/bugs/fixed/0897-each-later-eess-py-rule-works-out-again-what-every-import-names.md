# Bug 0897: each later eess-py rule works out again what every import names

## Status

- **State:** Fixed — 2026-12-28, on `eess-py-parse-once`, the second piece of
  [plan 1070](../../plans/completed/1070-eess-py-does-its-work-once.md). The design is
  [spike 0895](../../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md)'s.
- **Severity:** Medium: a cost, never a verdict. 78% of a later import rule on Django (about 1.1 of 1.5 s of CPU), 66% on
  pydantic (0.25 of 0.37 s), 83% on fastapi (0.3 of 0.4 s), for each rule after the first.
- **Origin:** self-found. [Spike 0895](../../spikes/0895-where-the-time-of-an-eess-py-import-rule-goes.md), what is left once
  [bug 0876](./0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md) is fixed.
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-28

## Symptom

Rules of the form `modules(p).should().not_import(modules_named(x))`, one after another on one handle, at ed6d5915 with
[bug 0876](./0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md)'s fix. Each works out what every
import names, though the project, its environment and its runs are the same:

| project  | imports worked out by each rule | CPU of a later rule |
| -------- | ------------------------------- | ------------------- |
| Django   | 19,427                          | 1.4 to 1.5 s        |
| pydantic | 6,774                           | 0.33 to 0.40 s      |
| fastapi  | 5,788                           | 0.38 to 0.44 s      |

Measured again 2026-12-26 by [spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), at cf772243, by timers in an example: a later import rule on Django 0.89 to 1.06 s, 0.70 to 0.74 s of it what the imports name (19,427 worked out again); a later cycle rule 1.5 s, 0.93 to 0.98 s of it the same (29,967).

## Root cause

`Modules::readings` is kept nowhere. What it asks of the disk, of the resolver and of each module's place is kept
(`Memo`, the resolver's own answers, the read), but the answer for one import is put together again for each rule. eess-ts
resolves a project's imports once and keeps them as its edges.

## Fix

`Modules::readings` keeps its answer in the run's `Memo`, by the file and the whole import as it is written, and hands the
same answer to every later rule. It goes with the runs, whose key holds the environment, the roots in their order, the
runs and the host's words, and with the read.

- **The trap, closed by construction.** The one thing of `Modules` that is a rule's is what the rule says the standard
  library's modules hold (`named_stdlib_modules`). A reading is worked out by modules that hold none of it
  (`Modules::of_no_rule`), so no kept answer can have read it. Read from the code: nothing a reading asks reads it today
  (its three readers are in `defined.rs`, which the rules' own names go through), so no answer moves by that.
- **What a reading does to the resolver is kept as it was.** Working one out lets go of the questions about the order of
  the roots that the resolver held as turned on, as soon as it asks an order; a kept reading lets them go too. One that
  asks no order (a relative import in a file no order loads) is worked out each time, as before.
- **Its weight is counted with the run** (`Memo::weight`), at 2 KB for each reading, which is what was measured.
- **The readings of a process are counted where each is worked out** (`eess_py_native::readings_worked_out`), for the test.

**The cost is memory, and it is not small.** A reading holds the modules it names whole, each with its names and places,
once for each import that names them: 1.9 to 2.6 KB for an import. See the figures below. Holding a module once for all the
imports that name it would take most of that back; it changes what every reader of a reading reads, and is not built:
[bug 1072](../1072-a-kept-reading-holds-each-module-it-names-whole-once-for-each-import.md).

**The graph of cycles is not kept.** What is left of a second cycle rule on Django is 0.42 to 0.45 s, the graph built again
for the condition. Few projects have two cycle rules, and under half a second each is not worth another thing held:
decided here, as [spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md) left it to be.

## Verification

Measured 2026-12-28 with [bug 0896](./0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)'s fix (before) and
with this one (after), by [spike 1027](../../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md)'s timers and
example, on its projects, CPython 3.12.15: the import rule, the cycle rule, the import rule of another module and the
cycle rule again, each its own request on one handle, the two engines in turn, twice, at a load of 3 on 12 cores (a
minute for the four runs); and the spike's two orders on the three projects for the answers and the memory (two and a
half minutes).

- [x] A test counts the readings worked out by a second rule on one handle: none
      (`native/crates/eess-py-native/tests/readings_once.rs`). Six rules over a project of eleven imports: eleven worked out
      by each rule before the fix; by the first alone with it, and by the first cycle rule what only a cycle rule asks.
      Each answer on the kept handle is a fresh handle's.
- [x] The kept law of `random_rules.py` green: CI's step with its written seed, every request asked again on a kept handle.
      **"Red with a rule's own names left in a kept answer" is answered otherwise than written:** no reading reads a
      rule's names, so there is none to leave. What holds it is that a reading is worked out by modules with none
      (a unit test of `modules.rs`, and a sabotage row that hands them the rule's), and a row that keeps a reading by its
      import alone, another file's.
- [x] What the memo weighs counted with the read: `Memo::weight`, pinned by the same unit test and a row.
- [x] A second cycle rule on Django measured again: 0.42 to 0.45 s where it was 1.08 s. The graph is not kept (above).

      | CPU of a rule, on one handle          | Django, before | after          | pydantic, before | after          |
      | ------------------------------------- | -------------- | -------------- | ---------------- | -------------- |
      | the import rule first (with the read) | 2.75 to 2.79 s | 2.78 to 2.81 s | 0.65 to 0.67 s   | 0.67 to 0.70 s |
      | the cycle rule after it               | 1.06 to 1.09 s | 0.62 to 0.63 s | 0.20 to 0.21 s   | 0.11 to 0.12 s |
      | the import rule of another module     | 0.63 to 0.65 s | 0.15 to 0.17 s | 0.14 to 0.17 s   | 0.03 s         |
      | the cycle rule again                  | 1.08 s         | 0.42 to 0.45 s | 0.22 s           | 0.08 to 0.09 s |

      Of a later import rule on Django, what the imports name took 0.58 to 0.85 s and takes 0.02 s (19,427 asked, none
      worked out). On the largest project, judged with a bare environment, it took 1.7 to 2.6 s of a later import rule and
      takes 0.1 to 0.15 s; that rule's 7 to 14 s are the 80,000 findings it writes, and do not move by this.

      Every answer of the spike's two orders on the three projects is the same text before and after, by its hash: 45
      answers. The recorded sets (`py-rules`, `py-facts`) are unchanged and green.

      **Memory:** the process's peak, before and after. After the import rule, the cycle rule and another import rule:
      Django 640 and 718 MB (29,899 readings kept), pydantic 195 and 213 MB (8,172), the largest project 2,914 and 3,132 MB
      (124,178). Over the eight rules of the spike's first order: 1,016 and 1,094 MB, 278 and 296 MB, 5,611 and 5,846 MB.
      So a later import rule on Django is half a second shorter for 78 MB more held, 8% of the peak.
