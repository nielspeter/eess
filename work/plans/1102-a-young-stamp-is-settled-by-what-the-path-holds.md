# Plan 1102: a young stamp is settled by what the path holds

## Status

- **State:** Draft — a design, reviewed 2026-12-28 with pull request #501: it can go to Ready under seven conditions, which
  are written into it below as its own ("Conditions of the review"). It is not built now. Its first task, and the
  condition of Ready, is an ADR for its trust decisions, which is the owner's to read. By the decision of 2026-12-28 on
  [spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s options: its option C
  is the cure for the time.
- **Priority:** Medium — a cost, never a verdict. Every run made within two seconds of a change pays it, which is the
  run a coding agent makes after each edit and the one CI makes after a checkout.
- **Effort:** Medium — the ADR first, then about a day for the kernel's half in one pull request. What a host stamps
  for itself is left.
- **Created:** 2026-12-28
- **Context:** [bug 1085](../bugs/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md),
  whose peak is fixed and whose time stays open for this.

## Problem

A read that began less than two seconds after a path it depends on changed is never handed out again
(`Fingerprint::holds`, `native/crates/eess-kernel-native/src/door.rs`). The rule is right: a stamp is a path's kind,
length, times and inode, and on a file system whose clock is coarse a second change of the same length within the same
grain leaves every one of them as it was, so a kept read would be answered for a file that is no longer what was read
(git's "racily clean" entries; [bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md),
[bug 0717](../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md)).
[Bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) kept it on purpose.

Its cost is that the answer to "can this stamp be trusted" is "no, read everything again", for every rule until two
seconds have passed. Measured by
[spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md): 14 rules over 200 files take
2.49 s right after one `touch`, for 0.64 s at rest; five rules read, parse and resolve the project five times.

Git's own answer to such an entry is not to distrust the whole index: it compares the file's content. That is this plan.

## Decisions

- **A young stamp is settled by content, and only by content.** Where every stamp of a read equals the disk's and some
  are young, `holds()` asks the disk again for what each young path held and compares it with what the read recorded.
  Equal: the read holds. No stamp is ever trusted sooner than today, so nothing of
  [ADR-009](../../adr/009-agent-first-failure-surfaces.md) or
  [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) is traded: a green still rests on what was read.
- **The kernel records what a path held, as a digest, where the read goes through its door.** The recorder keeps the
  digest beside the stamp. The kernel keeps no bytes: a dialect that keeps them (eess-py's `Reading`) keeps them for
  itself.
- **The digest is SHA-256.** `sha2` is a dependency of the kernel's crate already, a cryptographic digest leaves no
  question whether it is evidence enough for a pass, and Rust and a Python host can both compute it. SipHash only if
  SHA-256's cost on the door's reads is measured and shown to matter.
- **A young path with no digest never holds.** The door hands out a path's whole `Metadata`
  (`Door::metadata`, `Door::symlink_metadata`), so that a read "only asked what the path is" is held by no type: its
  caller may have read the length or a time. And no digest would mean two things, "only stat'd" and "content read, none
  recorded". So the absence of a digest is never a reason to hold. Should a later change relax it for some path, it
  records a kind of its own for that path, never the absence.
- **What a host stamped for itself stays as it is, and piece 2 is left.** `Fingerprint::seen` (the Python host's derived
  roots and environment) carries no digest, so by the decision above it never holds while young, as
  [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) left it. The two
  are one decision: leaving piece 2 is safe only while a young path with no digest never holds.
- **Every method of the door is decided, one by one:**

  | the door's method              | what it returns of the path | young, it is                                    |
  | ------------------------------ | --------------------------- | ----------------------------------------------- |
  | `read`, `read_to_string`       | its bytes                   | digested                                        |
  | `list`, `read_dir`             | its entries                 | digested (each entry's name and kind, in order) |
  | `read_link`                    | its target                  | digested                                        |
  | `canonicalize`                 | its real path               | digested                                        |
  | `metadata`, `symlink_metadata` | its whole metadata          | not holding: no digest                          |
  | `is_file`, `is_dir`, `exists`  | what it is                  | not holding: no digest                          |

- **"Proven" has one order.** For a young path: take the clock; stamp the path; read it and compare the digest; stamp it
  again and require the two stamps equal. It is proven, and compared no more, only where the clock taken first is two
  seconds or more after the stamp's latest time. Inside the window it holds for that check and is compared at the next.
- **The trust decisions are an ADR's before this is Ready.** They extend what a pass may rest on
  ([ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md)) and how an instrument that cannot know answers
  ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)): written as an amendment in that
  family, with its Enforcement rows, read by the owner. It is this plan's first task and its condition; it is not drafted
  here.

## Conditions of the review

The review of pull request #501 (2026-12-28) lets this plan go to Ready under seven conditions, accepted as the plan's
own. Each is written where it belongs above and below; listed here so that none is lost:

1. The red test drives the real door: a read through the real door, the text changed, and only the recorded stamp forged
   to equal the disk's; one each for `read`, `list` and `read_link`. The test that sets a file's times back is shown
   running, not skipped, on at least one of CI's platforms.
2. The digest is SHA-256.
3. A young path with no digest never holds; a relaxation records a kind of its own.
4. The host's own stamps stay as today and piece 2 is left, as one decision with the third.
5. Every method of the door is listed with what it does while young.
6. "Proven" fixes its order: the clock, the stamp, the read and the comparison, the stamp again.
7. The trust decisions go into an ADR before Ready.

## What each dialect gets

The function is the kernel's, so each dialect gets it for what it reads through the door, with no line of its own:

- **eess-py:** the project's read (`disk::Reading`, every path). The run right after a change reads the project once.
- **eess-ts:** the shared project's fingerprint (`loading.rs`, `shared_read`) and a rule's own read: read from the code
  that both are taken through the door; to be measured in piece 1, since
  [spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md) did not run eess-ts in
  the window.
- **eess-md:** a corpus is held by its ticket and its parses by their text, so no kept read of it is refused by the
  window today; nothing changes.

## Piece 0 — the ADR

The decisions above that are about trust, as an amendment in the family of
[ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) and
[ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md), with Enforcement rows that name the
tests of "What it must prove". Read by the owner before anything is built.

**Files changed:** `adr/`, `CLAUDE.md`'s index.

## Piece 1 — the kernel settles a young stamp by a digest

```rust
/// What a path held when the read asked for it, as the door returned it: a file's bytes, a folder's entries, a link's
/// target or a path's real path, as a SHA-256 digest. A path asked only what it is has none, and never holds young.
struct Held([u8; 32]);

pub struct Recorder {
    started: SystemTime,
    asked: Mutex<HashMap<Asked, (Option<Stamp>, Option<Held>)>>,
    torn: AtomicBool,
    /// The young paths that compared equal after their window: settled for good.
    proven: Mutex<HashSet<Asked>>,
}

pub fn holds(&self) -> bool {
    // As today: every stamp equal. Then, for each young one that is not proven:
    //   no digest                       -> does not hold
    //   now = the clock; stamp; read and digest; stamp again
    //   the two stamps differ, or the digest differs from the recorded -> does not hold
    //   equal, and now - the stamp's latest time >= RACY -> proven
    //   equal, inside the window        -> holds for this check, compared again at the next
}
```

**Files changed:** `native/crates/eess-kernel-native/src/door.rs`, `stamp.rs`; no dialect's source. The Python host's
`derived` op is untouched.

## Piece 2 — a host's own stamps carry a digest (left)

Left, by the review: the seam's `derived` op would take a digest with each stamp the host took, so that the roots and the
environment the Python host derives are settled the same way. Until it is built those never hold while young, which is
what makes leaving it safe. It changes the request's schema, so it would be a plan of its own.

## What it must prove

- **Red first, the false green [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  feared, through the real door:** a path is read through the door of a real read; what it holds is changed to another
  of the same length; only the recorded stamp is forged, to equal the disk's as it is now. The read does not hold. Once
  each for `read` (a file's text), `list` (a folder's entries) and `read_link` (a link's target).
- **The same without a forged record, where a platform lets it be made:** a file written again with another text of the
  same length and its times set back (`set_times`). It needs a stamp that holds no time of change: Windows, where
  `Stamp::of` records none. On Linux and macOS a file's time of change cannot be set, so there the test above is the
  proof and this one says by name that it does not run. CI has no Windows job (read 2026-12-28: no workflow names one), and none is added for this (decided 2026-12-28). So this condition of the review cannot be met as it is written: when the plan is taken up it goes back to the reviewer, to be stated again for the platforms CI runs, before Ready.
- **The read made in the window is kept:** `tests/one_read_held.rs`'s project, three rules right after the files are
  written: one read, 3 parses for 3 files, where today there are three reads.
- **The comparing ends, in its order:** a count of the comparisons a check makes; none at the first check made two
  seconds after the change, and none after. A path whose stamp moved between the two stamps of one comparison does not
  hold.
- **A young path with no digest does not hold:** one asked by `metadata` alone, and one a host stamped for itself.
- **No answer moves:** the recorded sets of every dialect, the sabotage matrix's `--check`, the random step.
- **A sabotage row for each branch:** a young path with no digest holds; a digest that differs holds; a path is proven
  inside its window; the second stamp is not taken.

## What it costs, measured

Measured 2026-12-28 by a script that reads every Python file again and compares it with a kept copy, lists every folder
and resolves every path, best of five, warm, at a load of 9 on 12 cores. It is Python and reads through the page cache:
the order of the cost, not the kernel's figure.

| project                                                                                                                         | Python files | folders | read again and compared | stamped alone | one read of the project |
| ------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------- | ----------------------- | ------------- | ----------------------- |
| the reproduction of [bug 1083](../bugs/fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md)         | 3,007        | 2       | 54 ms (8.6 MB)          | 7 ms          | about 2 s               |
| Django                                                                                                                          | 2,923        | 3,274   | 155 ms (19.4 MB)        | 19 ms         | about 1.6 s             |
| the small project of [spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md) (14 rules) | 203          | 2       | 3 ms (0.6 MB)           | under 1 ms    | about 0.3 s             |

Right after a checkout every file is young, so each rule in the window compares them all: 14 rules on Django would spend
about 2 s comparing where they spend the window reading today, and nothing after it. After one edit one file is young,
and a check costs what its stamps cost. Hashing as the door reads adds to every read: to be measured in piece 1 against
the 0.3 s that Django's walk and reads take.

## Test inventory

- `door.rs`: the four tests of "What it must prove", and the existing tests of the racily-clean rule unchanged.
- `eess-py-native/tests/one_read_held.rs` and `reads_once.rs`: the counts in the window.
- eess-ts: one test that a project read in the window is kept and a changed file is seen, through its public door.
- The reproduction of [bug 1085](../bugs/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md)
  on a wheel: the run right after `touch` takes what the run at rest takes.

## Out of scope

- One read for one run, whatever its stamps
  ([spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s option D): refused,
  for it is the trade [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  rejected.
- A read kept across processes.
- A shorter window: two seconds is the coarsest grain a file system in use has.

## Progress

- [x] Reviewed 2026-12-28, with its three questions decided: SHA-256; a young path with no digest never holds; piece 2
      left.
- [ ] Piece 0: the ADR of its trust decisions, read by the owner. The condition of Ready.
- [ ] Piece 1: the kernel settles a young stamp by a digest.
- [ ] Piece 2: a host's own stamps carry a digest. Left by the review; a plan of its own if it is taken up.
