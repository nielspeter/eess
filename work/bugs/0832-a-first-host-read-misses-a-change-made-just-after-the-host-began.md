# Bug 0832: a first host read misses a change made just after the host began

## Status

- **State:** Draft. Reproduced. The fix is a decision (below).
- **Severity:** High: a false green, for one rule. The first time the engine is asked about a derivation of eess-py's host
  ([bug 0797](./fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)), it answers "holds" unless an
  input's stamp is later than the time the host began (`changed_since_begun`). A file's times come from a coarser clock
  than the one that names that beginning, so a file written just after the host began can carry a time before it. That
  rule is then judged on a derivation the disk no longer supports. At the next rule the kept read is too young to vouch
  for (the racily-clean rule), and the host derives again.
- **Origin:** self-found. Writing the sabotage rows for bug 0797's mechanism (#399): a test of a read let go, re-asked
  after a write, answered "holds".
- **Reported:** 2026-12-19

## Symptom

In `native/crates/eess-py-native/src/derived.rs`'s test of a read let go:

1. The test took `at` from `SystemTime::now()`.
2. It asked twice.
3. It wrote `pyproject.toml`.
4. It asked about the derivation begun at `at` again.

The answer was `{"holds": true}`. Printed: `at` = 1797644754.621621174 s, the file's mtime after the write =
1797644754.620811690 s, 0.8 ms before `at`. On the same read, `changed_since_begun()` was false and `holds()` was false.

## Reproduction

The test `a_host_read_let_go_is_read_again_as_the_disk_says` as written in the sabotage commit of
[bug 0830](./fixed/0830-thirty-sabotage-rows-of-eess-py-name-text-that-moved.md)'s follow-up, on Linux (this machine:
kernel 7.0, `/tmp`).

## Root cause

- `changed_since_begun` (`native/crates/eess-kernel-native/src/door.rs`) compares a stamp's later time with the read's
  beginning, which the host took from the clock.
- The file system stamps a file from a coarser clock, so a change after the beginning can be stamped before it. The
  comparison cannot tell such a change, whatever the margin, short of the racily-clean window itself.
- `HostReads::holds` answers a first read by that comparison alone.

## Fix

Not built: it changes the mechanism under review.

- **Recommended:** a first read holds as a kept one does, by `holds()`. Every input must have changed at least 2 s
  before the host began and be unchanged since, which tells a change after the beginning by its young stamp, however
  it is stamped. `changed_since_begun` then has no caller and goes. The cost: a derivation from an input younger than
  2 s is made once more (right after an install, the environment once more, about 17 ms on the trial).
- **Rejected:** a margin on the comparison (a change "after the beginning minus a tick"). No margin short of the
  racily-clean window is known to hold on every file system, and that window is `holds()`.

## Verification

- [ ] The test of a read let go answers "does not hold" after the write, with no sleep added before it.
- [ ] A test that a first read from an input changed less than 2 s before the host began does not hold.
- [ ] The cold first run of the trial measured again, as [bug 0831](./fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) measured it.
