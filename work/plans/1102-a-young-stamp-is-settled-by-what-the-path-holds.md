# Plan 1102: a young stamp is settled by what the path holds

## Status

- **State:** Draft — a design for review, by the decision of 2026-12-28 on
  [spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)'s options: its option C
  is the cure for the time and is reviewed before anything is built. Nothing here is built.
- **Priority:** Medium — a cost, never a verdict. Every run made within two seconds of a change pays it, which is the
  run a coding agent makes after each edit and the one CI makes after a checkout.
- **Effort:** Medium — about a day and a half in two pull requests: the kernel's half (a day), then what a host stamps
  for itself (half a day), which may be left.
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
  are young, `holds()` asks the disk again for what each young path held (a file's bytes, a folder's entries, a link's
  target) and compares it with what the read recorded. Equal: the read holds. No stamp is ever trusted sooner than
  today, so nothing of [ADR-009](../../adr/009-agent-first-failure-surfaces.md) or
  [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) is traded: a green still rests on what was read.
- **The kernel records what a path held, as a digest, where the read goes through its door.** `Door::read`,
  `Door::list` and `Door::read_link` have what they return in hand; the recorder keeps a digest of it beside the stamp.
  The kernel keeps no bytes: a dialect that keeps them (eess-py's `Reading`) keeps them for itself.
- **The digest is 128 bits from the standard library's SipHash, two keys.** No new crate. To be reviewed: whether 128
  bits of a keyed hash that is no cryptographic one is evidence enough for a pass, or whether a dialect that holds the
  bytes compares the bytes. A collision needs a second change within the grain, of the same length, that also collides.
- **A young path that compared equal after its window is settled for good.** A comparison made two seconds or more after
  the path's latest time proves the stamp: any later change moves a time. The recorder marks it, and later checks
  compare stamps alone. So the comparing ends with the window: a handle that lives on (a `pytest` session) pays it once.
- **What the door did not read is not settled by this.** A path asked only for its kind or its real path depends on its
  stamp's kind and inode, which a change within the grain that keeps them does not move in any way the read used: its
  times were never what the read depended on. Today `settled` counts them as timed where they are files; under this
  plan a young file that was only stat'd is compared by nothing and counts as settled only if the review agrees that
  kind, length and inode are all such a read used. If not, it stays as today: young, so the read does not hold.
- **What a host stamped for itself** (`Fingerprint::seen`: the Python host's derived roots and environment) carries no
  digest, for the host read it. It stays as [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  left it until piece 2, which sends a digest with each stamp.

## What each dialect gets

The function is the kernel's, so each dialect gets it for what it reads through the door, with no line of its own:

- **eess-py:** the project's read (`disk::Reading`, every path). The run right after a change reads the project once.
- **eess-ts:** the shared project's fingerprint (`loading.rs`, `shared_read`) and a rule's own read: read from the code
  that both are taken through the door; to be measured in piece 1, since
  [spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md) did not run eess-ts in
  the window.
- **eess-md:** a corpus is held by its ticket and its parses by their text, so no kept read of it is refused by the
  window today; nothing changes.

## Piece 1 — the kernel settles a young stamp by a digest

```rust
/// What a path held when the read asked for it, where the door had it in hand: a file's bytes, a folder's entries
/// or a link's target, as a digest. `None` where the read asked only what the path is.
struct Held(u128);

pub struct Recorder {
    started: SystemTime,
    asked: Mutex<HashMap<Asked, (Option<Stamp>, Option<Held>)>>,
    torn: AtomicBool,
    /// The young paths that compared equal after their window: settled for good.
    proven: Mutex<HashSet<Asked>>,
}

pub fn holds(&self) -> bool {
    // As today: every stamp equal. Then, for each young one that is not proven:
    //   no digest            -> does not hold (as today)
    //   digest of the disk now != recorded -> does not hold
    //   equal, and now - latest >= RACY -> proven
    //   equal, inside the window -> holds for this check, compared again at the next
}
```

**Files changed:** `native/crates/eess-kernel-native/src/door.rs`, `stamp.rs`; no dialect's source. The Python host's
`derived` op is untouched.

## Piece 2 — a host's own stamps carry a digest (may be left)

The seam's `derived` op takes a digest with each stamp the host took, so that the roots and the environment the Python
host derives are settled the same way. It changes the request's schema, so it is a pull request of its own, and only if
piece 1's measurement shows the derivations are what is left of the window.

**Files changed:** `native/crates/eess-seam`, `packages/py/src/eess_py/_runtime.py`, the request's schema.

## What it must prove

- **Red first, the false green [bug 0831](../bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  feared:** a file changed within the grain, to another text of the same length, with every time and its inode as they
  were, is seen: the read does not hold and the next rule answers by the new text. On a file system with fine times no
  second write keeps its times, so the kernel's test builds the read's record by hand (`Fingerprint::seen` with equal
  stamps and another digest) and a second test writes through a clock it sets back (`set_times`), skipped by name where
  the change time cannot be set.
- **The read made in the window is kept:** `tests/one_read_held.rs`'s project, three rules right after the files are
  written: one read, 3 parses for 3 files, where today there are three reads.
- **The comparing ends:** a count of the comparisons a check makes; none at the first check made two seconds after the
  change, and none after.
- **No answer moves:** the recorded sets of every dialect, the sabotage matrix's `--check`, the random step.
- **A sabotage row for each branch:** a young path with no digest holds; a digest that differs holds; a path is proven
  inside its window.

## What it costs, measured

Measured 2026-12-28 by a script that reads every Python file again and compares it with a kept copy, lists every folder
and resolves every path, best of five, warm, at a load of 9 on 12 cores. It is Python and reads through the page cache:
the order of the cost, not the kernel's figure.

| project                                                                                                                         | Python files | folders | read again and compared | stamped alone | one read of the project |
| ------------------------------------------------------------------------------------------------------------------------------- | ------------ | ------- | ----------------------- | ------------- | ----------------------- |
| the reproduction of [bug 1083](../bugs/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md)               | 3,007        | 2       | 54 ms (8.6 MB)          | 7 ms          | about 2 s               |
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

- [ ] Reviewed, and the three questions it leaves decided: the digest or the bytes; a file that was only stat'd; piece 2.
- [ ] Piece 1: the kernel settles a young stamp by a digest.
- [ ] Piece 2: a host's own stamps carry a digest, or left with its measurement.
