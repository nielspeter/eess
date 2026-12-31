# [Spike 1074](./1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md): why a run right after a change reads the project for every rule

Run 2026-12-28, time-boxed to one hour (it used about that), on `fix-eess-py-read-once-a-run`, for
[bug 1085](../bugs/fixed/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md): a rule file
of two rules, run right after a file of the project changed, costs about twice in time and in peak memory. The question:
which work is done twice, why a second rule makes the first read not be kept, and whether that must be so.

**Answer: it is the kernel's rule for a read that cannot yet be trusted, working as it was decided, and every rule of
the run pays for it until two seconds have passed since the change.** A read that began less than two seconds after any
file it depends on changed is never handed out again (`Fingerprint::holds`, the racily-clean rule of
[bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md) and
[bug 0717](../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md)), so the next rule
reads the whole project again, and so does each rule after it until one begins its read two seconds after the change.
The cost is therefore not "twice": it is the rest of those two seconds, filled with reads, and one read more. The
doubled peak is a second thing, and need not be so: the read that is not trusted is held until the one that replaces it
is made. Nothing is fixed here: the first is a decision about trust, which is brought back with its options.

## What the family already does

- **One rule for every kept read.** A stamp (kind, length, times) read less than `RACY`, two seconds, after the path
  changed is not settled: a second change within a coarse clock's grain would leave it as it was (git's "racily clean"
  entries; `native/crates/eess-kernel-native/src/stamp.rs`). A read with one unsettled stamp never holds
  (`native/crates/eess-kernel-native/src/door.rs`, `settled`). eess-ts's project reuse and eess-md's corpus stand on the
  same function, so they pay the same way.
- **The same cost was met once before and narrowed, not removed:**
  [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md), for the roots the
  Python host derives. Its fix split what is derived so that a young input derives only its own part again, and it
  records the decision this spike meets again: "Answering "holds" for a kept read that is unsettled while every stamp is
  equal stays rejected: that is a false green on a file system with coarse times".
- **The tests know it.** `tests/reads_once.rs` waits 2.2 s before it counts: a read of a file "changed less than two
  seconds before it began never is" kept.

## Method

- **The records' reproductions as written**, against eess-py 1.0.0 from PyPI on Python 3.13: the generated project of
  3,001 files of [bug 1083](../bugs/fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md), and the
  three runs of [bug 1085](../bugs/fixed/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md).
- **A small project** made the same way (200 modules, 14 import rules in one file, one `project(".")`), for the adopter's
  shape: many rules, each of them fast. Timed with `/usr/bin/time`, at a load of 6 to 8 on 12 cores.
- **The engine's counters**, in a scratch test that is not kept: five import rules on one handle over 31 files, right
  after the files are written, 2.2 s later, at once again, and the same after one module is written again. Counted: the
  handle's reads and runs made, `parses()` and `readings_worked_out()`.
- **The code read**: `Held::project` (`native/crates/eess-py-native/src/judge.rs`), the kernel's `door.rs`, `stamp.rs`
  and `bounded.rs`.

## Measured

**The reproduction, released package** (3,001 files, two rules in one file):

| before the run             | wall   | peak memory |
| -------------------------- | ------ | ----------- |
| the files written just now | 5.38 s | 1,744 MB    |
| nothing, files at rest     | 2.36 s | 894 MB      |
| nothing                    | 2.06 s | 894 MB      |
| `touch pkg/m1.py`          | 3.74 s | 1,743 MB    |
| nothing                    | 2.31 s | 894 MB      |

**The small project, released package** (200 modules, 14 rules, or 1):

| run                                     | wall   | user CPU | peak memory |
| --------------------------------------- | ------ | -------- | ----------- |
| 14 rules, files at rest                 | 0.64 s | 0.56 s   | 93 MB       |
| 14 rules, right after `touch pkg/m1.py` | 2.49 s | 2.20 s   | 149 MB      |
| 14 rules, the run after it              | 0.65 s | 0.58 s   | 92 MB       |
| 14 rules, 1 s after the touch           | 1.58 s | 1.37 s   | 149 MB      |
| 14 rules, 2.1 s after the touch         | 0.54 s | 0.48 s   | 93 MB       |
| 1 rule, files at rest                   | 0.31 s | 0.26 s   | 92 MB       |
| 1 rule, right after the touch           | 0.38 s | 0.33 s   | 92 MB       |

The run right after a change ends about two seconds after the change, whatever it would have taken: 2.49 s for 0.64 s;
started one second into the window, 1.58 s. That is the adopter's 3.1 to 3.9 s against 1.1 s.

**The counters** (five rules, 31 files, one handle):

| when                              | reads | runs made | parses | readings worked out |
| --------------------------------- | ----- | --------- | ------ | ------------------- |
| the files just written            | 5     | 5         | 155    | 300                 |
| 2.2 s later                       | 1     | 1         | 31     | 60                  |
| at once again                     | 0     | 0         | 0      | 0                   |
| one module written again, at once | 5     | 5         | 155    | 300                 |
| 2.2 s later                       | 1     | 1         | 31     | 60                  |
| at once again                     | 0     | 0         | 0      | 0                   |

Everything is done again for each rule, not one thing: the project is read, its files parsed, the runs made and what
each import names worked out, five times for five rules. The first read made after the window is the first one kept.

## Findings

1. **A read made in the window is never kept, so the window is filled with reads.** `Held::project` hands out the kept
   read only where `reading.holds()`. `holds()` is false for good where one timed stamp was younger than two seconds
   when the read began; the read made in its place begins later, and is settled only if it begins two seconds after the
   change. A rule file of one rule never asks a second time, which is why it does not pay.
2. **The cost is bounded by the window, not by the project:** at most two seconds of reads and one read more, on any
   project. A large project pays one read more (its rules are slower than the window); a small one with many rules pays
   close to the whole two seconds. Every dialect pays it: the rule is the kernel's.
3. **It is not the like of a kept read wrongly thrown away.** The read is refused by the rule that
   [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) kept on purpose,
   for the reason it gives: on a file system whose times are coarse, a second change within the same grain leaves the
   stamp as it was, and a kept read would be answered for a file that is no longer what was read.
4. **The doubled peak is another thing, and need not be so.** `Held::project` makes the new read first and puts it in
   the old one's place after (`self.kept.replace`), so two reads of the project are held while the second is made. The
   kernel's `BoundedMap` has no way to let one entry go; the read that does not hold could be let go before the next is
   made.
5. **Which file was touched does not matter**, as the bug saw: any path the read stamped by its times counts, the rule
   file and `pyproject.toml` among them where they lie in what the walk reads.

## Options

None is built. The first is a decision about what a run may trust, which is the owner's.

| option                                                        | what it does                                                                                                                                                                                                                                                                                                                                               | what it costs or risks                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | size                                       |
| ------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| A. Leave it                                                   | Nothing. The pages say that the first run after a change takes up to two seconds longer.                                                                                                                                                                                                                                                                   | The adopter's every run after an edit, and CI's after a checkout, as measured.                                                                                                                                                                                                                                                                                                                                                                                                                        | none                                       |
| B. Let the read that does not hold go before the next is made | The peak in the window is the peak at rest (1,743 MB to about 894 MB in the reproduction). No time is won.                                                                                                                                                                                                                                                 | Nothing of trust. The kernel's `BoundedMap` gains a way to let one entry go; one line in `Held::project`. Other holders of the map are not touched.                                                                                                                                                                                                                                                                                                                                                   | about an hour                              |
| C. A young stamp is settled by what the file holds            | Where every stamp is equal and some are young, `holds()` reads those paths again and compares what it reads with what the read kept (a file's bytes, a folder's entries, a path's real path): git's own answer to a racily clean entry. A read made in the window is then kept, and each later rule pays for reading the young paths, not for the project. | Nothing of trust: a change within the grain is seen by its bytes. The kernel's read records stamps and not contents; eess-py's `Reading` keeps the bytes and listings it read, so the comparison can be eess-py's, over the kernel's list of what was asked. Right after a checkout every file is young, and each rule reads them all again to compare (8 MB in the reproduction; milliseconds beside 2 s of parsing). eess-ts and eess-md keep their own, and are not helped until they do the same. | about a day, a design to be reviewed first |
| D. One run, one read                                          | The host says where a run begins, and a read made in the run is handed to every rule of that run while its stamps are equal, settled or not.                                                                                                                                                                                                               | **A risk to accept:** a second change to a file during the run, within its clock's grain, is not seen by the rules after it. Milliseconds on the file systems in use; real on one with times of one or two seconds. It is what [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) rejected for a kept read; within one command it is "the run judged what it read", which a compiler also says.                                                    | about half a day                           |

## Recommended

B now, for it gives the peak back and decides nothing. C as the cure for the time, as a design reviewed before it is
built: it keeps the rule's promise and removes its cost, and it is the answer of the precedent the rule was taken from
(git's). D only if C is judged too much: it is the one option that trades certainty for time.

## Risk

- The times are of a busy machine, one or two runs each; the counts are exact.
- That every stamp the walk takes is "timed" was read from `settled`, not measured path by path: which paths make a read
  young was seen for a module, as the bug saw it for `pyproject.toml` and the rule file.

## Not measured

- eess-ts and eess-md in the window: read from the code that they stand on the same function, not run.
- Option C's cost of comparing: estimated from the bytes, not built.
- A file system with coarse times.

## Artefacts (outside the repository)

The two generated projects, the scratch test of the counters and its output were kept in the session's cache folder and
are not committed: the tables above are what they gave.
