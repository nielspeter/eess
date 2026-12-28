# [Spike 0895](./0895-where-the-time-of-an-eess-py-import-rule-goes.md): where the time of an eess-py import rule goes

Run 2026-12-22, time-boxed to two hours, on `eess-py-import-cost`, cut from `eess-py` at 0f722e8d and measured again on
ed6d5915. The question is [bug 0876](../bugs/fixed/0876-an-eess-py-import-rule-costs-many-seconds-each-on-a-large-project.md)'s:
one import rule over every module of a large project takes many seconds of CPU, and takes most of them again for each later
rule on the same handle, though the project's read and its runs are kept. What does a rule do more than once, what does a
later rule do again and why, and what would keep it, by what key, until when?

**Answer: one question, asked of a module for each of its imports and for each name taken of it, was answered each time by
looking at every read the module has.** It is whether the module may give itself names that nothing in it writes
(`defined::may_add`: `globals()`, `exec`, `sys.modules`, …). It turns on the module's text alone, and nothing kept it. It was
51 to 76% of a first rule's CPU and 83 to 92% of a later one's on the three projects. It is worked out once now, as the text
is read, and lives and goes with the module's facts. That, and handing the project's own parsed files to the read instead of
parsing them again, are built with this record, each in a commit of its own: a later rule takes a seventh to an eighteenth of
what it took, a first one a third to a sixth, with the same findings. The rest is a design (below).

## What the family already does

1. **What turns on a file's text alone is a fact of the file, read once with it.** eess-ts resolves a project's imports once
   and keeps them as its edges, and what no rule needs until one asks is made once and kept with the project (`Project::exports`,
   a `OnceLock`; [spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md)). The cure here is that way,
   and adds no cache: the answer is a field of `Facts`.
2. **A kept read is handed out only while its fingerprint holds, checked once per rule**
   ([bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)), every path asked of the
   disk goes through one door that stamps it ([bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md),
   [bug 0717](../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md)), and no answer of the disk
   outlives its read ([bug 0721](../bugs/fixed/0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md)).
   eess-py reads by that door since [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md).
3. **What a rule asks is the rule's own, never kept for the next**, and the law that holds it asks every request again,
   shuffled, on one handle ([spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md)). A design that
   keeps more between rules is judged by that law.
4. **Work is counted in the test that pins it**, not timed (the kernel's count of its patterns' runs, `glob.rs`; the door's
   count of what was asked, `tests/reads_once.rs`).

## Method

- **Projects**: Django (f16e25dc, 2,921 modules, 19,427 imports), pydantic (1642a816, 462, 6,774) and fastapi (05e6df7e,
  1,233, 5,788), each with its own environment on CPython 3.12.
- **Rules**: `modules(p).should().not_import(modules_named("sqlite3"))`, the same again, then the same of `json` and of
  `asyncio`, on one handle.
- **Counts before times**: a scratch build with a counter at the head of each function that asks or makes an answer (46 of
  them), keyed by what was asked, printed after each rule: how often, how many different keys, how many of them an earlier
  rule had asked. `strace -c -f` for the system calls.
- **Profiles**: `perf` is not allowed on this machine (`perf_event_paranoid` 4), so a sampler of the process's CPU (a
  `SIGPROF` timer of 4 ms, whole stacks), over the engine built with line tables and no counter. Stacks walked by frame pointers alone lose the caller of
  every sample in libc, half of them here: the first profile of the new base was thrown away for it.
- **Times**: CPU of the process per rule, the two engines in turn, the machine's load beside each. The machine was shared
  throughout, so a ratio is worth more than a time.

## Measured

**CPU per rule**, at ed6d5915 (before) and with both commits (after), the engine's own binary, in turn, two rounds on Django
and three on the others, at a load of 22 to 30 on 12 cores. The answers are byte for byte the same before and after.

| project  | first rule, before | after        | a later rule, before | after          |
| -------- | ------------------ | ------------ | -------------------- | -------------- |
| Django   | 44.2 to 44.5 s     | 9.4 to 9.5 s | 17.7 to 18.1 s       | 1.4 to 1.5 s   |
| pydantic | 14.1 to 14.7 s     | 2.2 to 2.5 s | 6.1 to 6.8 s         | 0.33 to 0.40 s |
| fastapi  | 4.4 to 4.5 s       | 1.4 to 1.6 s | 2.7 to 2.9 s         | 0.38 to 0.44 s |

At 0f722e8d, through Python and the wheels, one round at a load of 19 to 26: Django 43.1 and 17.0 s before, 9.4 and 1.45 s
after; pydantic 14.1 and 6.5, then 2.4 and 0.38; fastapi 4.3 and 2.5, then 1.6 and 0.37; the same answers, and the process's
peak memory fell from 973 to 576 MB, 323 to 199 and 184 to 118, for each project file's facts were held twice.

**How often each thing is asked**, at ed6d5915, before the cure where no row says otherwise. Every row is the same at
0f722e8d; between the two an import is resolved 6 to 26% oftener in a first rule (76,829 times for 68,846 on Django), with
the same number of different questions:

| of one rule                                 | Django first | Django later | pydantic first | pydantic later | fastapi first | fastapi later |
| ------------------------------------------- | ------------ | ------------ | -------------- | -------------- | ------------- | ------------- |
| whether a module may give itself names      | 77,252       | 37,331       | 17,684         | 10,262         | 8,794         | 8,626         |
| of so many modules                          | 2,262        | 2,257        | 450            | 448            | 1,046         | 1,046         |
| reads looked at for it                      | 29,970,409   | 15,224,745   | 10,683,505     | 6,249,914      | 1,823,598     | 1,818,007     |
| the same, after the cure                    | 394,334      | 0            | 138,685        | 0              | 69,599        | 0             |
| texts parsed for their facts                | 5,184        | 0            | 912            | 0              | 2,279         | 0             |
| the same, after the cure                    | 2,922        | 0            | 462            | 0              | 1,233         | 0             |
| texts parsed for what they bind by one name | 4,563        | 0            | 531            | 0              | 438           | 0             |
| of so many files                            | 838          |              | 88             |                | 173           |               |
| imports whose readings are worked out       | 19,427       | 19,427       | 6,774          | 6,774          | 5,788         | 5,788         |
| paths asked of the disk through the door    | 25,381       | 0            | 5,443          | 0              | 6,658         | 0             |

**System calls** (`strace -c -f`, at 0f722e8d with the cure, which changes none of them): one rule makes 28,071 `statx`,
79,376 `readlink`, 6,506 `openat` and 6,736 `getdents64` on Django; a second one adds 21,756 `statx` and 3 `openat`. On
pydantic it adds 4,939 `statx`, on fastapi 5,158. That is the check of the fingerprint: a later rule reads nothing of the disk
again.

**Where the CPU goes**, as a share of the samples of each rule (4 ms; freeing the handle at the end left out):

| share of the rule                                  | Django first | later | pydantic first | later | fastapi first | later |
| -------------------------------------------------- | ------------ | ----- | -------------- | ----- | ------------- | ----- |
| **before:** whether a module may give itself names | 69%          | 88%   | 76%            | 92%   | 51%           | 83%   |
| reading and parsing the files, twice               | 13%          | 0     | 13%            | 0     | 26%           | 0     |
| **after:** reading and parsing the files           | 35%          | 0     | 43%            | 0     | 41%           | 0     |
| parsing a text again for one name                  | 23%          | 0     | 21%            | 0     | 11%           | 0     |
| what each import names (`readings`)                | 14%          | 78%   | 14%            | 66%   | 49%           | 83%   |
| the calls that import a module by name             | 44%          | 2%    | 35%            | 4%    | 1%            | 0     |

The rows overlap: a text parsed again for one name is parsed under `readings` or under the calls that import by name.

## Findings

1. **A repeated scan, not a repeated read.** `may_add` walked the module's reads and made eleven strings for each
   (`format!("{by}.")`), which is why half of its time was in the allocator. It was asked for every import of the file that
   writes it, before anything looked at whether the import is relative, and for every name taken of a module.
2. **Its cost is imports times the reads of the file that writes them,** plus names taken times the reads of the module they
   are taken of: 1.0 to 1.3 µs for each read looked at, on all three projects, by the difference between the two engines. This
   is why pydantic, with a third of fastapi's modules, cost three times as much: 609 reads were looked at for each question
   there, 211 in fastapi, 408 in Django. What the imports reach, and the environment, are not the measure.
3. **It came with a fix, and nothing counted it.** Before 6b9c3722 (2026-12-19,
   [bug 0846](../bugs/fixed/0846-a-package-a-module-sets-through-its-globals-is-not-read.md)) only a relative import asked whether
   its module sets its own package, and that looked at no read. That commit asks it of every import, and lets the answer turn on
   the scan, a day after
   [spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md) measured the runs. The door's counts in
   `tests/reads_once.rs` did not move, for it asks nothing of the disk. A test counts it now.
4. **Between two rules the handle throws away one thing, and rightly:** which functions import a module by name, asked with a
   budget that is the rule's own (`Memo::forget_the_rule`). Everything else a later rule did again was never kept: the scan,
   and what each import names.
5. **Each file of the project was parsed twice:** once for the project, once for whoever asked what an import of it reaches,
   for the project did not hand its facts to the read that keeps them. Both came from one function (`read_file`) and one read,
   so they were the same facts.
6. **What is left of a later rule grows with the imports alone:** 55 to 75 µs for each, on all three.

## What is built

1. **Whether a module may give itself names is a fact of its text** (`Facts::may_add`, worked out at the end of `facts::read`).
   It is kept by the key the facts are kept by, the file's path and Python's version in the project's read, and is stale when
   they are: when the read's fingerprint no longer holds. It is no recorded fact, so `facts_cases` does not hold it and the
   recordings are unchanged. In the dialect: what gives a Python module names is Python's.
2. **The project hands each file's facts to its read** (`project::load`), as the read keeps every other file's. The read they
   are handed to is the one they were read through, so nothing outlives the disk's state it was read from.

`bindings.rs` and `modules.rs`, which two open branches change, are untouched. Neither commit keeps anything new between two
rules but the facts themselves.

## Recommended, not built

1. **[Bug 0896](../bugs/fixed/0896-eess-py-parses-a-text-again-for-each-name-asked-of-it.md): what a module binds on its ways, kept with
   its facts.** `binds_on_every_way` and `always_binds` parse the whole text for each name. 11 to 23% of a first rule now, about
   2.2 s on Django. **Kept:** the module's own statements as that analysis reads them (what each binds and takes away, its
   branches, its line), without expressions, with the text's facts. **Key:** the file's path and Python's version, in the read.
   **Stale:** with the facts. **Where:** the dialect. Not the parsed tree itself, which is many times the text. It rewrites the
   analysis that [bug 0851](../bugs/fixed/0851-a-name-a-module-imports-from-itself-as-it-runs-is-read-as-bound.md) has just
   widened, so it follows the branches that still change it.
2. **[Bug 0897](../bugs/fixed/0897-each-later-eess-py-rule-works-out-again-what-every-import-names.md): what each import names, kept
   with the run.** 66 to 83% of a later rule now, about 1.1 s on Django. This is eess-ts's way with its edges. **Kept:** the
   answer of `Modules::readings`, in the run's `Memo`. **Key:** the file and the import's place in it; the run is the memo's
   own, and the runs' key holds the environment, the roots and their order. **Stale:** with the runs, which go with the read.
   **Where:** the dialect. **The trap:** an answer that read anything of the rule's (`named_stdlib_modules`, the names it asks
   for) would be another rule's. Today none does, by reading the code; the design is to make it so by type, the function that
   works it out given what has no such field, and to hold it by the kept law of `random_rules.py`. Its weight has to be counted
   in `Memo::weight`: 19,427 answers on Django.
3. **Not worth a change:** asking whether an import is relative before asking whether the module sets its own package. The
   question is a lookup now.

Neither needs the kernel: it owns the door, the stamp and the bounded map, and both answers go with what those already hold.

## Risk

- A field worked out as the facts are read is worked out for every file, whatever the rule asks: one walk of each module's
  reads, 394,334 on Django, under 0.2% of a first rule's samples.
- The counts are of these three projects. A project whose modules each hold tens of thousands of reads was the worst case
  before, and is not one now.

## Not measured

- Windows and macOS. The cause is no system call, so nothing is expected to differ.
- The twenty-member workspace of [spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md), whose runs
  multiply the questions an import asks.
- The two designs' savings: each is the share it has now, not a prototype's.

## Artefacts (outside the repository)

The counters' script, the sampler, the requests and the profiles were kept in the session's scratch folder and are not
committed: the counts above are what they gave.
