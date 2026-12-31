# Plan 1102: a young stamp is settled by what the path holds

## Status

- **State:** Done — built 2026-12-31 on `a-young-stamp-is-settled-by-bytes`, in one pull request. Frozen 2026-12-30, the day the owner accepted its trust decisions, which are part 5 of
  [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md). Reviewed 2026-12-28 with pull request #501, under seven
  conditions, which are written into it below as its own ("Conditions of the review"), and changed 2026-12-30 in three places
  ("What changed on 2026-12-30"), which the session that leads the work accepted. By the decision of 2026-12-28 on
  [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s options: its option C
  is the cure for the time.
- **Priority:** Medium — a cost, never a verdict. Every run made within two seconds of a change pays it, which is the
  run a coding agent makes after each edit and the one CI makes after a checkout.
- **Effort:** Medium — the ADR first, then about a day for the kernel's half in one pull request. What a host stamps
  for itself is left.
- **Created:** 2026-12-28
- **Context:** [bug 1085](../../bugs/fixed/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md),
  whose peak is fixed and whose time stays open for this.

## Problem

A read that began less than two seconds after a path it depends on changed is never handed out again
(`Fingerprint::holds`, `native/crates/eess-kernel-native/src/door.rs`). The rule is right: a stamp is a path's kind,
length, times and inode, and on a file system whose clock is coarse a second change of the same length within the same
grain leaves every one of them as it was, so a kept read would be answered for a file that is no longer what was read
(git's "racily clean" entries; [bug 0712](../../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md),
[bug 0717](../../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md)).
[Bug 0831](../../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) kept it on purpose.

Its cost is that the answer to "can this stamp be trusted" is "no, read everything again", for every rule until two
seconds have passed. Measured by
[spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md): 14 rules over 200 files take
2.49 s right after one `touch`, for 0.64 s at rest; five rules read, parse and resolve the project five times.

Git's own answer to such an entry is not to distrust the whole index: it compares the file's content. That is this plan.

## Decisions

- **A young stamp is settled by content, and only by content.** Where every stamp of a read equals the disk's and some
  are young, `holds()` asks the disk again for what each young path held and compares it with what the read recorded.
  Equal: the read holds. No stamp is ever trusted sooner than today, so nothing of
  [ADR-009](../../../adr/009-agent-first-failure-surfaces.md) or
  [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md) is traded: a green still rests on what was read.
- **The kernel records what a path held, as a digest, where the read goes through its door.** The recorder keeps the
  digest beside the stamp. The kernel keeps no bytes: a dialect that keeps them (eess-py's `Reading`) keeps them for
  itself.
- **It is recorded where the stamp is not settled when the read began** (changed 2026-12-30). One clock judges both what is
  digested and what is compared: the read's beginning, by `Stamp::settled`. Not the clock of the moment a path is asked: a file
  1.5 s old when the read began and asked for a second later would be old enough by that clock, so nobody would digest it, and
  too young by the read's beginning, so the read would never hold. That is safe, and it would leave the cost on a large project,
  whose read takes longer than a second. A run at rest has no such stamp and hashes nothing.
- **The digest is SHA-256.** `sha2` is a dependency of the kernel's crate already, a cryptographic digest leaves no
  question whether it is evidence enough for a pass, and Rust and a Python host can both compute it. The files of the
  reproduction of [bug 1083](../../bugs/fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md)'s size
  (3,001, 4.2 MB) take 6 ms (Python's `hashlib`, 2026-12-30).
- **A young path with no answer recorded never holds.** Should an answer be left out by mistake, or be a host's own, the read is
  made again: the absence of a digest is never a reason to hold.
- **"What is it" is a question of its own, answered by the stamp** (changed 2026-12-30). The kind of a path is in its stamp, so
  equal stamps are equal answers, young or not, and there is nothing to read again. It is recorded as that question, never as a
  digest that is missing. The door hands out the kind alone, where today it hands out the whole `Metadata`: by the type, no
  caller can have read a length or a time. Every caller takes only the kind today (read 2026-12-30: eess-py's `Reading::kind`,
  the kernel's walk, eess-ts's resolver and its listing of a tsconfig's files).
- **What a host stamped for itself stays as it is, and piece 2 is left.** `Fingerprint::seen` (the Python host's derived
  roots and environment) carries no digest, so by the decision above it never holds while young, as
  [bug 0831](../../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) left it. The two
  are one decision: leaving piece 2 is safe only while a young path with no digest never holds. Its cost, measured 2026-12-30 on
  eess-py 1.1.3: after a change of `pyproject.toml` the roots are derived again for each rule, 5 ms each time for 200 modules and
  60 ms for 3,000; after a change of a module they are not.
- **Every method of the door is decided, one by one:**

  | the door's method                                        | what it returns of the path | young, it is                                                                            |
  | -------------------------------------------------------- | --------------------------- | --------------------------------------------------------------------------------------- |
  | `read`, `read_to_string`                                 | its bytes                   | digested                                                                                |
  | `begins`                                                 | its first bytes             | digested, as a question of its own for that many bytes                                  |
  | `list`, `read_dir`                                       | its entries                 | digested (each entry's name and kind, in order, and whether the folder can be searched) |
  | `read_link`                                              | its target                  | digested                                                                                |
  | `canonicalize`                                           | its real path               | digested                                                                                |
  | `metadata`, `symlink_metadata`: they return the kind now | what it is                  | the question "what is it": held by the stamp                                            |
  | `is_file`, `is_dir`, `exists`                            | what it is                  | the same                                                                                |

  An answer that is an error (a file that cannot be read) is an answer: digested by its kind. A path where nothing was has no
  stamp and no age: it must still not be there, as today. One question asked twice in one read and answered in two ways is a
  read that met a change: `torn`.

- **The comparing ends by moving the read's beginning** (changed 2026-12-30). `holds()` takes the clock first. Where that check
  finds every path of the read equal, the stamps and each young answer, the read's beginning moves to that clock, and
  `Stamp::settled` judges by it from then on: a path two seconds old by it is compared no more, a younger one is compared at the
  next check. One path that is not equal, one young path with no answer recorded, a host's own young stamp among them, or a read
  that is `torn`: the read does not hold, and nothing moves.
- **`torn` is final.** A read that stamped one path in two ways never holds, whatever its bytes say after: what it was made of is
  not known to be one state of the disk.
- **The trust decisions are an ADR's before this is Ready.** They extend what a pass may rest on: written 2026-12-30 as part 5 of
  [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md), with its Enforcement rows, and accepted that day by the owner.

## What changed on 2026-12-30

The design was read against the code before it was built, and three things in it changed. Each says which condition of the review
it touches, and why nothing is trusted that was not.

1. **Digested only where the stamp is not settled.** The review took it that every read would be hashed; no condition says so.
   A settled stamp is trusted by today's rule and is compared with nothing, so its digest would never be asked for.
2. **"What is it" is answered by the stamp: in place of condition 3's "metadata never holds".** Condition 3 lets a later change
   relax it for a path that records a kind of its own, never by the absence of a digest, and this is that. It is no weaker: the
   answer is a field of the stamp, and the stamps are compared in every check. As it stood, one young file that is only asked
   what it is, as a resolver asks of each file it meets, would have kept the whole read from holding.
3. **The beginning moves: in place of condition 6's order (the clock, the stamp, the comparison, the stamp again) and its list of
   proven paths.** The clock still comes first. The second stamp is not needed, by today's own rule. A change made after that
   clock gets a time later than the clock less two seconds, the coarsest grain; a path the clock settles last changed two seconds
   before it or earlier. So its stamp differs at every later check, as it does for a read that began then. A change made
   before the clock is in what was compared. And every path must be equal in that one check, where the list settled each by itself.

Condition 1 asked for a second test, with a file's times set back, on one of CI's platforms. The test below is taken as enough: a
stamp off Unix holds no time of change, so there nothing would have to be forged, and CI has no job off Unix; on Linux and macOS
nobody can set the time of change back, and that one field is all the test forges.

## Conditions of the review

The review of pull request #501 (2026-12-28) lets this plan go to Ready under seven conditions, accepted as the plan's
own. Each is written where it belongs above and below; listed here so that none is lost:

1. The red test drives the real door: a read through the real door, the text changed, and only the recorded stamp forged
   to equal the disk's; one each for `read`, `list` and `read_link`. The test that sets a file's times back is shown
   running, not skipped, on at least one of CI's platforms: set back 2026-12-30, above.
2. The digest is SHA-256.
3. A young path with no digest never holds; a relaxation records a kind of its own. Used 2026-12-30 for "what is it".
4. The host's own stamps stay as today and piece 2 is left, as one decision with the third.
5. Every method of the door is listed with what it does while young.
6. "Proven" fixes its order: the clock, the stamp, the read and the comparison, the stamp again. Replaced 2026-12-30 by the
   beginning that moves.
7. The trust decisions go into an ADR before Ready.

## What each dialect gets

The function is the kernel's, so each dialect gets it for what it reads through the door. The lines it changes itself are those
that ask what a path is, for the door returns the kind:

- **eess-py:** the project's read (`disk::Reading`, every path). The run right after a change reads the project once.
- **eess-ts:** the shared project's fingerprint (`loading.rs`, `shared_read`) and a rule's own read: read from the code
  that both are taken through the door; to be measured in piece 1, since
  [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md) did not run eess-ts in
  the window.
- **eess-md:** a corpus is held by its ticket and its parses by their text, so no kept read of it is refused by the
  window today; nothing changes.

## Piece 0 — the ADR

The decisions above that are about trust, as part 5 of [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md), with
Enforcement rows for "What it must prove" (`pending` until piece 1 makes them). Written 2026-12-30, and accepted
that day by the owner.

**Files changed:** `adr/`.

## Piece 1 — the kernel settles a young stamp by a digest

As built, in short (`door.rs`):

```rust
/// What a read asked of a path. `Kind` is answered by the stamp; each other question by a digest of what the disk said.
enum Question { Kind, Bytes, Begins(u64), Entries, Paths, Target, RealPath }

/// A SHA-256 of one answer: what was read, or the error's kind.
struct Answer([u8; 32]);

struct Known {
    stamp: Option<Stamp>,
    /// What was asked of it while its stamp was young, each with the answer. Empty for a host's own stamp.
    asked: Vec<(Question, Option<Answer>)>,
}

/// What one read depended on: the one record of a `Recorder` and of a `Fingerprint`.
struct Kept {
    /// When the read began, or the clock before the last check that found every path equal.
    began: SystemTime,
    asked: HashMap<Asked, Known>,
    torn: bool,
}

/// How many answers were asked for again, or `None` where the read does not hold.
fn check(&mut self, clock: impl FnOnce() -> SystemTime) -> Option<usize> {
    // now = the clock
    // torn, or a young path that nothing is recorded of -> does not hold
    // a stamp that is not the disk's                    -> does not hold
    // for each question of each young path: ask again; another answer, or none recorded -> does not hold
    // every path equal                                  -> began = now; holds
}
```

A `Fingerprint` (eess-ts keeps one beside its project) carries the same record and the same beginning, so its check moves it too.

**Files changed:** `native/crates/eess-kernel-native/src/door.rs`, `stamp.rs`, `file_walk.rs`; the callers of `metadata` in
`native/crates/eess-py-native/src/disk.rs`, `native/crates/eess-ts-native/src/disk.rs` and `tsconfig.rs`; the sabotage rows; and
`docs/python.md`, "Where the rules run", which says what the first run after a change costs today. The Python host's `derived` op is
untouched.

## Piece 2 — a host's own stamps carry a digest (left)

Left, by the review: the seam's `derived` op would take a digest with each stamp the host took, so that the roots and the
environment the Python host derives are settled the same way. Until it is built those never hold while young, which is
what makes leaving it safe. It changes the request's schema. What it costs is recorded as
[bug 1229](../../bugs/1229-py-the-roots-are-derived-again-for-each-rule-just-after-a-change-of-pyproject.md).

## What it must prove

- **Red first, the false green [bug 0831](../../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  feared, through the real door:** a file is read through the door of a real read; another text of the same length is written in its
  place, and its modified time is set back. The test asserts that the time of change is the one field of the stamp that differs,
  and copies that field into the record: what a coarse clock would have given. The read does not hold. The first text written
  again, the same way: it holds. Once each for `read` (a file's text), `list` (a folder's entries) and `read_link` (a link's
  target, whose inode moves too, for a link is made anew).
- **The read made in the window is kept:** `native/crates/eess-py-native/tests/one_read_held.rs`'s project, three rules right
  after the files are written: one read, 3 parses for 3 files, where today there are three reads. Five rules on
  [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s 31 files: one read, 31 parses.
- **A file 1.5 s old when a read of longer than a second begins:** the read holds. It is the case where two clocks would differ.
- **The comparing ends:** the clock is given to the check, so no test waits. A count of what a check compared: all that is young
  in the window, and none from the second check on that began two seconds after the change.
- **The beginning does not move** in a check where one path is not equal, nor for a read with a host's own young stamp in it.
- **A young path with no answer recorded does not hold,** and a `torn` read does not, with every byte as it was.
- **A young path that was only asked what it is holds** while it is that, and not once a folder stands in its place.
- **No answer moves:** the recorded sets of every dialect, the sabotage matrix's `--check`, the random step.
- **A sabotage row for each branch:** a young path with no answer holds; an answer that differs holds; the beginning moves where a
  path was not equal; the clock is taken after the comparison; a torn read is saved by its bytes; what is digested is judged by the
  clock of the moment.

## What it costs, measured

Measured 2026-12-28 by a script that reads every Python file again and compares it with a kept copy, lists every folder
and resolves every path, best of five, warm, at a load of 9 on 12 cores. It is Python and reads through the page cache:
the order of the cost, not the kernel's figure.

| project                                                                                                                            | Python files | folders | read again and compared | stamped alone | one read of the project |
| ---------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------- | ----------------------- | ------------- | ----------------------- |
| the reproduction of [bug 1083](../../bugs/fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md)         | 3,007        | 2       | 54 ms (8.6 MB)          | 7 ms          | about 2 s               |
| Django                                                                                                                             | 2,923        | 3,274   | 155 ms (19.4 MB)        | 19 ms         | about 1.6 s             |
| the small project of [spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md) (14 rules) | 203          | 2       | 3 ms (0.6 MB)           | under 1 ms    | about 0.3 s             |

Right after a checkout every file is young, so each rule in the window compares them all: 14 rules on Django would spend
about 2 s comparing where they spend the window reading today, and nothing after it. After one edit one file is young,
and a check costs what its stamps cost. Hashing as the door reads adds to a read of young files alone: to be measured in piece 1,
right after a checkout, against the 0.3 s that Django's walk and reads take.

**Built, and measured 2026-12-31** by the commands themselves, the engines of 1.4.0's last candidate and of the branch in turn, five
times each, Python 3.13 and Node 24, medians. The projects are generated: 200 modules with fourteen rules, and 3,000 with two.
Django (2,923 Python files, fourteen rules) was measured alone, three times each, at a load of 4.4 on 12 cores before it and 3.5 after.

| run                                 | at rest, before | at rest, now | after one `touch`, before | now    | every file written, before | now    |
| ----------------------------------- | --------------- | ------------ | ------------------------- | ------ | -------------------------- | ------ |
| eess-py, 14 rules over 200 modules  | 0.41 s          | 0.43 s       | 2.29 s                    | 0.41 s | 2.31 s                     | 0.52 s |
| eess-py, 2 rules over 3,000 modules | 3.20 s          | 3.05 s       | 5.60 s                    | 3.24 s | 5.23 s                     | 2.94 s |
| eess-py, 14 rules on Django         | 3.87 s          | 3.73 s       | 5.59 s                    | 3.78 s | 5.86 s                     | 4.00 s |
| eess-ts, 14 rules over 200 modules  | 0.23 s          | 0.20 s       | 0.61 s                    | 0.19 s | 0.58 s                     | 0.22 s |
| eess-ts, 2 rules over 3,000 modules | 1.11 s          | 1.07 s       | 1.83 s                    | 1.24 s | 1.83 s                     | 1.26 s |

The peak of memory is the same in every column (eess-py 93 and 899 MB, Django 605 MB, eess-ts 107 and 356 MB), but for eess-ts in the
window before: up to 383 MB.

So with every file young, as after a checkout, what is hashed and compared costs a run on Django about 0.3 s over one at rest, and not
the 2 s that the estimate above feared. Both engines found the same.

## Test inventory

- `door.rs`: the tests of "What it must prove". The one of a host's own stamps stands unchanged.
- `eess-py-native/tests/one_read_held.rs` and `reads_once.rs`: the counts in the window. The first no longer rests on the clock.
- eess-ts: one test that a project read in the window is kept and a changed file is seen, through its public door.
- The reproduction of [bug 1085](../../bugs/fixed/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md)
  on a wheel: the run right after `touch` takes what the run at rest takes.

## Out of scope

- One read for one run, whatever its stamps
  ([spike 1074](../../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s option D): refused,
  for it is the trade [bug 0831](../../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  rejected.
- A read kept across processes.
- A shorter window: two seconds is the coarsest grain a file system in use has.

## Progress

- [x] Reviewed 2026-12-28, with its three questions decided: SHA-256; a young path with no digest never holds; piece 2
      left.
- [x] Changed 2026-12-30 in three places, against the code; accepted by the session that leads the work.
- [x] Piece 0: the ADR of its trust decisions, part 5 of [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md). Accepted 2026-12-30 by the owner.
- [x] Piece 1: the kernel settles a young stamp by a digest. Built 2026-12-31. Three rules over files just written make one read
      and 3 parses where they made 3 and 9, five rules over 31 files one read and 31 parses where they made 5 and 155
      (`native/crates/eess-py-native/tests/one_read_held.rs`), and a run right after a change takes what a run at rest takes ("What it
      costs, measured").
- [x] Piece 2: a host's own stamps carry a digest. Not built here, by the review: moved to [bug 1229](../../bugs/1229-py-the-roots-are-derived-again-for-each-rule-just-after-a-change-of-pyproject.md), which has what it costs.
