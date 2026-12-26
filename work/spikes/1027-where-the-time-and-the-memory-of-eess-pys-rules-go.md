# [Spike 1027](./1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md): where the time and the memory of eess-py's rules go

Run 2026-12-26, time-boxed to two hours (it used about that), on `eess-py-spike-121`, cut from `eess-py` at cf772243, for
task 121 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md): the five clauses of work done more
than once that were split from task 107. The question: for one rule and for a rule of each subject on one handle, where do
the time and the memory go; is each of the five clauses still true, and what share is it; what does the family already do
about it; and which are worth building before the first release.

**Answer: two of the five are real and felt, and both are already Draft bugs; three are not worth building now.** A text
is still parsed again for the names asked of it ([bug 0896](../bugs/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)):
5,114 parses beyond the 2,922 of the facts on Django, about 3.2 s of the first rule that asks about imports. What each
import names is worked out again by every rule
([bug 0897](../bugs/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md)): 0.7 s of each later import
rule there and 0.95 s of each later cycle rule. The graph of cycles is built again for each condition, but two thirds of
that is the second bug. A cycle's causes cost nothing measurable, sharing between runs was measured and declined before,
and a cycle's way grows without bound only on a ring nobody has. The memory is the facts: on the largest project of the
corpus the records of its references and calls are 1.06 GB of a 1.7 GB peak, 284 MB of that unused capacity.

## What the family already does

1. **One read for a handle, checked once for each rule.** The kernel's door stamps every path asked of the disk, a kept
   read is handed out only while its fingerprint holds, and a handle keeps its reads in the kernel's bounded map by weight
   ([plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md),
   [spike 0786](./0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)). eess-py uses all of it, and
   `tests/reads_once.rs` counts it through the door. Measured here: eight rules on one handle read the project once.
2. **What a run is built from is kept with the read.** Each run's resolver and modules are kept in the held read, keyed
   by the environment and the runs ([spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md));
   that spike measured sharing answers between runs and did not recommend it.
3. **What turns on a file's text alone is a fact of the file; what no rule needs until one asks is made once and kept
   with the project.** eess-ts resolves a project's imports once and keeps them as its edges. eess-py does the second half
   in `Modules` (its `OnceLock`s: who bears a name, the calls that import by name, the anchors), and did the first for
   whether a module may give itself names ([spike 0895](./0895-where-the-time-of-an-eess-py-import-rule-goes.md)). What it
   does not yet keep is exactly eess-ts's edges: what each import names ([bug 0897](../bugs/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md)), and what a module binds on its ways
   ([bug 0896](../bugs/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md)). Neither needs a new mechanism: one is an answer in the run's memo, the other a fact of the text.

## Method

- **Projects**, each on CPython 3.12.15: Django (2,921 Python files, 19 MB of source) and pydantic (461) from the wide
  comparison, each with its own environment, read as the Python host reads one; and the largest project of the corpus
  (6,558 files, 71 MB), which has no environment here, so that every import of a package is one nothing holds. The corpus's
  middle project has under 200 files and reads in a quarter of a second, so pydantic is the middle one.
- **Rules**, each its own request on one handle, in this order, as `eess check` asks them: `functions` have type hints;
  `modules` are free of cycles; `modules` do not import `sqlite3`; the same of `json`; `calls` do not call `os.system`;
  `references` do not read `os.environ`; `exceptHandlers` are not silent; `variables` have type hints. The condition of
  `comments` was not judged as the harness wrote it, and is left out.
- **The engine has no timing switch.** A scratch build with a timer and a counter at the head of fourteen functions, and
  a weighing of each file's facts as they are made; an example that sends the requests and prints, for each rule, the
  process's CPU, its resident and peak memory, and the timers. Neither is committed. The workspace denies `unsafe`, so no
  counting allocator: memory is the process's (`VmRSS`, `VmHWM`), and the weights are counted from the records.
- **Twice each**, through the queue, at a load of about 20 on 12 cores: CPU of the process, since wall time is noise here.
  A timer's seconds include what it calls, so rows of one rule overlap where said.

## Measured

**CPU for each rule, on one handle** (two runs), and the peak memory of the eight:

| rule                            | pydantic       | Django         | the largest, no environment |
| ------------------------------- | -------------- | -------------- | --------------------------- |
| `functions` (reads the project) | 0.55 to 0.95 s | 1.97 to 2.12 s | 5.5 to 5.7 s                |
| `modules` free of cycles        | 1.29 to 1.94 s | 5.78 to 6.49 s | 10.9 to 11.3 s              |
| `modules` not importing, first  | 0.18 to 0.19 s | 0.89 to 1.06 s | 9.8 to 10.2 s               |
| the same of another module      | 0.18 s         | 0.95 to 1.05 s | 10.0 to 13.1 s              |
| `calls`                         | 0.13 s         | 0.47 to 0.50 s | 7.8 to 9.9 s                |
| `references`                    | 0.22 to 0.23 s | 0.62 to 0.70 s | 16.9 to 21.7 s              |
| `exceptHandlers`                | 0.01 s         | 0.03 s         | 0.03 to 0.04 s              |
| `variables`                     | 0.02 to 0.03 s | 0.26 to 0.28 s | 0.23 to 0.35 s              |
| all eight                       | 2.6 to 3.7 s   | 11.1 to 12.1 s | 61 to 72 s                  |
| peak memory                     | 246 MB         | 903 MB         | 5,277 MB                    |

The first rule that asks about imports pays for the names' nodes, which are then kept: asked first, the import rule takes
8.0 s on Django and the cycle rule after it 1.5 s.

**By phase, Django** (seconds of the timers; one handle):

| phase                                     | where it is paid                    | seconds                        | how often                             |
| ----------------------------------------- | ----------------------------------- | ------------------------------ | ------------------------------------- |
| the walk and the reads                    | the first rule                      | about 0.3                      | once                                  |
| parsing, with the scopes                  | the first rule                      | 0.80 to 0.91                   | 2,922 texts, once                     |
| the facts                                 | the first rule                      | 0.47 to 0.53                   | once                                  |
| **every parse beyond the facts' own**     | the first rule that asks of imports | **about 3.2**                  | **5,114 more parses**                 |
| the names' nodes, that reparsing among it | the same                            | 4.1 to 4.8                     | 86,207 asked; 0.05 s when asked again |
| **what each import names**                | **every import or cycle rule**      | **0.70 to 1.3**                | 19,427 to 29,967 for each rule        |
| the graph of cycles                       | every cycle condition               | 1.4 to 1.5 after the first     | built again each time                 |
| a cycle's causes                          | every cycle condition               | 0.02 to 0.03                   | 1,715 gatherings                      |
| a cycle's ways written                    | every cycle condition               | 0.001                          | 1,823 ways, 10,306 steps              |
| the names a rule asks for                 | every `calls` or `references` rule  | 0.000                          | once for a rule                       |
| each element asked of them                | the same                            | 0.44 to 0.68; 0.16 asked again | 190,533 and 369,584                   |
| selecting and judging without names       | `functions`, handlers, variables    | 0.004 to 0.18                  |                                       |
| writing the answer                        | every rule                          | under 0.05                     | 25 MB at most                         |

On pydantic the reparsing is 672 parses beyond 463, about 0.5 of the first import rule's 1.4 s.

**The largest project, with no environment**, is another measure: a project judged where its packages are not installed.
Each rule about imports or names answers 74,833 to 176,863 findings in 108 to 258 MB of JSON, and the eight rules peak at
5.3 GB. Its times are of making those findings, not of the five clauses.

**What the read holds.** After its first rule the process holds 580 to 760 MB on Django, by which rule is first, and
about 1,740 MB on the largest project: some 30 and 25 times the source. Weighed as the facts are made:

| of the facts                                     | Django | the largest |
| ------------------------------------------------ | ------ | ----------- |
| references, their records                        | 147 MB | 625 MB      |
| calls, their records                             | 107 MB | 301 MB      |
| of those two, capacity no record uses            | 75 MB  | 284 MB      |
| of those two, the 200 bytes of how each resolved | 112 MB | 416 MB      |
| the texts of references and calls                | 40 MB  | 132 MB      |
| scopes and their symbols                         | 22 MB  | 81 MB       |
| definitions, variables, imports                  | 20 MB  | 63 MB       |
| all the facts written as JSON, for comparison    | 171 MB | 650 MB      |

A reference's record is 280 bytes and a call's 392 before any of its texts; the largest project has 1,546,546 references
and 533,967 calls. What is not in the table (about half on Django, a third on the largest project) was not attributed: the
source bytes the read keeps, the allocator's own cost for several million small texts, and what a resolution holds outside
its record.

## The five clauses

| clause                                | done more than once today?                                                                                                                                                              | share                                                                                                                                                                 | the change, and whose files                                                                                                                                                                                          | what it can break                                                                              |
| ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| a cycle's causes gathered once        | yes, for each module (`Cycles::not_known`): 1,715 gatherings on Django, 4,956 on the largest                                                                                            | 0.03 s; under 1%                                                                                                                                                      | none recommended                                                                                                                                                                                                     |                                                                                                |
| the graph of cycles built once        | yes, for each condition: 1.4 to 1.5 s for a second cycle rule on Django                                                                                                                 | about 1.5 s more where there are two cycle rules; 0.93 to 0.98 s of it is [bug 0897](../bugs/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md) | [bug 0897](../bugs/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md) first; then the graph's own half second, kept with the run by whether deferred imports count (`cycles.rs`, `modules.rs`) | the `cycles` set, byte for byte                                                                |
| the names asked for built once        | no: the nodes are kept for the project (0.05 s when asked again), and a rule's own names cost nothing                                                                                   | none                                                                                                                                                                  | none                                                                                                                                                                                                                 |                                                                                                |
| lookups shared across runs            | not measured again: [spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md) measured it, kept each run's resolver and modules, and declined sharing answers | 0800: the trial's 13 rules went from 0.72 to 0.82 s to 0.38 to 0.45 s by what was built                                                                               | none                                                                                                                                                                                                                 |                                                                                                |
| a cycle's way shortened               | it is unbounded: a ring of 3,000 modules writes 9,003,000 steps, a 148 MB answer, 760 MB at peak, 1.8 s                                                                                 | none on a real project: Django's 1,823 ways hold 10,306 steps, under six each                                                                                         | a cap in `Cycles::cycle` and in the reference evaluator, said in the message                                                                                                                                         | the `cycles` set where a recorded way is longer than the cap; the evaluator's words            |
| the project parsed once for each rule | the facts: once for a handle (2,922 parses for eight rules). **But each text is parsed again for names: 8,036 parses of 2,922 files** on Django, 1,135 of 463 on pydantic               | **about 3.2 s of 8.0 on Django's first import rule, 0.5 of 1.4 on pydantic's**                                                                                        | [bug 0896](../bugs/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md): what a module binds on its ways kept with its facts (`bindings.rs`, `facts.rs`)                                                   | every set that asks about imports or names: `imports`, `identity`, `breaks`, `cycles`, `names` |

The chain of 2,000 computed imports that once took 790 MB is gone by another decision: a computed import is out of scope
and gives no cause ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)). Four chains of 2,000
modules written for this spike (a computed `import_module`, one by a constant, `__import__` of an input, an import nothing
holds) each took 0.15 to 0.21 s and 23 to 37 MB.

## Recommended

Before the first release, in this order, each about a day:

1. **[Bug 0896](../bugs/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md): a text is parsed once.** A user's first import or cycle rule on a project the size of Django goes from
   about 8 s to about 5; on pydantic from 1.4 to 0.9. It is in `bindings.rs`, which another branch holds now, so it
   follows that branch. The design is [spike 0895](./0895-where-the-time-of-an-eess-py-import-rule-goes.md)'s.
2. **[Bug 0897](../bugs/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md): what each import names is kept with the run.** A project with ten import rules, which is what layering
   rules are, saves 0.7 s for each after the first on Django (about 6 s of 10), and each later cycle rule 0.95 s. The
   design and its trap (an answer that read anything of the rule's) are [spike 0895](./0895-where-the-time-of-an-eess-py-import-rule-goes.md)'s.
3. **The facts' vectors shrunk to what they hold**, in `facts::read`: 75 MB of about 580 on Django, 284 MB of 1,740 on the
   largest project, with no answer changed. An hour, to be measured before it is claimed, for an allocator may keep what
   is given back.

Not before the release:

- **A cycle's causes gathered once:** nothing measurable is saved. Dropped, with the measurement above as the reason.
- **Lookups shared across runs:** measured and declined by [spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md). Dropped.
- **The graph of cycles kept:** measure again after [bug 0897](../bugs/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md); what is left is half a second for each cycle rule after the
  first, and few projects have two.
- **A cycle's way shortened:** [bug 1029](../bugs/1029-a-cycles-way-is-written-whole-however-long-the-cycle.md), Draft. No
  real project is near it.
- **How each reference and call resolved, 200 bytes in every record:** the larger cut of memory (416 MB on the largest
  project), and a change to a type every rule reads. A task of its own after the release, with a measurement first.
- **A project judged without its environment** answers hundreds of megabytes:
  [bug 1028](../bugs/1028-a-project-judged-without-its-packages-answers-hundreds-of-megabytes.md), Draft.

## Risk

- The timers overlap and add their own cost where a function is entered a million times; shares are of what was timed,
  not of a profile.
- The 3.2 s of reparsing is every parse beyond the facts' own, counted in one place; it was not split by who asked.
- Memory is the process's, not the heap's: an allocator that keeps what was freed makes a peak look like what is held.

## Not measured

- A workspace of several runs ([spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md)'s trial).
- The Python host's own time (reading the environment, the callback of an author's function) and the kernel's report.
- CPython 3.13 to 3.15, macOS and Windows.
- What either bug's cure saves: each figure is the share it has now, not a prototype's.

## Artefacts (outside the repository)

The scratch instrumentation (a patch of timers), the example that sends the requests and the logs were kept outside the
tree and are not committed.
