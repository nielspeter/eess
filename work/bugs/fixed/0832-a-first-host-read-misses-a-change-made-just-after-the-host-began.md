# Bug 0832: a first host read misses a change made just after the host began

## Status

- **State:** Fixed — 2026-12-19, on `eess-py-host-door`, as the coordinator decided with the reviews of #399.
- **Severity:** High: a false green, for one rule. The first time the engine is asked about a derivation of eess-py's host
  ([bug 0797](./0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)), it answers "holds" unless an
  input's stamp is later than the time the host began (`changed_since_begun`). A file's times come from a coarser clock
  than the one that names that beginning, so a file written just after the host began can carry a time before it. That
  rule is then judged on a derivation the disk no longer supports. At the next rule the kept read is too young to vouch
  for (the racily-clean rule), and the host derives again.
- **Origin:** self-found. Writing the sabotage rows for [bug 0797](./0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)'s mechanism (#399): a test of a read let go, re-asked
  after a write, answered "holds". The architecture and enforcement reviews of #399 found the same flaw by other paths
  (their B1, B2, C1, C2, I1, I2), with reproductions.
- **Reported:** 2026-12-19

## Symptom

In the test of a read let go of `derived.rs` (then eess-py's, `native/crates/eess-py-native/src/`):

1. The test took `at` from `SystemTime::now()`.
2. It asked twice.
3. It wrote `pyproject.toml`.
4. It asked about the derivation begun at `at` again.

The answer was `{"holds": true}`. Printed: `at` = 1797644754.621621174 s, the file's mtime after the write =
1797644754.620811690 s, 0.8 ms before `at`. On the same read, `changed_since_begun()` was false and `holds()` was false.

## Reproduction

The test of a read let go in eess-py's `derived.rs`, as it stood before this fix, on Linux (this
machine: kernel 7.0, `/tmp`). The reviews' reproductions are under the enforcement review's `review-399-probes/`
(`probes.py p1_deleted_file_unlisted_parent`, `p2_folder_created`, `p3_cwd_changed`, `p3b_root_symlink_retargeted`,
`p4_pth_names_absent_folder`, `p6_refusal_swallowed`, `p7_evicted_or_new_handle`, `p9_link_retargeted_old_targets`).

## Root cause

The engine judged a derivation by stamps it took itself, after the host had read: against a time (`at`), never against
what the host saw.

- `changed_since_begun` (`native/crates/eess-kernel-native/src/door.rs`) compared a stamp's later time with the host's
  start. The file system stamps a file from a coarser clock, so a change after the start can be stamped before it, and a
  stamp in the two seconds before the start was trusted: the racily-clean rule skipped.
- A path gone before the engine's first stamp had no stamp, so no change; a folder made where the host probed none is
  not timed; a link retargeted is stamped through. The engine then kept its own stamps as the baseline, so the stale
  derivation held for the life of the `Project`.
- A read the engine let go (or a new or cleared handle) was asked again as a first read: trusted.
- `fresh()` took a declined or faulted answer as "holds".
- The folder the roots were derived in (the working directory, a root that is a link) and the folders a `.pth` line
  names were not inputs.

## Fix

The host sends what it saw, and the engine judges it by the kernel's own rule:

- **The host stamps before it reads.** `packages/py/src/eess_py/_roots.py`: `stamp()` takes the kernel's `Stamp` in
  `os.stat`'s fields (kind, length, time of modification in ns, time of change, inode, device; none of the last three off
  POSIX, as in the kernel), asked as the kernel asks (`follow`, `unfollowed`, `listed`), absent paths as `null`. Every
  helper the derivation reads through stamps first and answers from that stamp; a path stamped twice differently marks
  the derivation torn. The environment's script names its site folders, `.pth` files, each folder a `.pth` line names
  and `pyvenv.cfg`, which the host stamps after it (a change after the derivation began is younger than the racily-clean
  rule trusts).
- **The engine compares them by the kernel's rule.** `eess_kernel::door::Fingerprint::seen` builds the kernel's own
  `Fingerprint` from the host's stamps (with the door's projection of a folder's times, and torn where one path has two
  stamps), and `holds()` judges it: each stamp against the disk as it is now, every stamp settled against the
  derivation's start. `changed_since_begun` and both `begun_at`s are removed.
- **Nothing is kept.** `HostReads` is removed: every ask brings its stamps, so no record lost or never had is taken as
  unchanged.
- **The kernel's operation.** With no holder left, nothing in the question is Python's: `derived` is the kernel's
  (`native/crates/eess-kernel-native/src/derived.rs`, the `eess` dialect, the schema's `eess-derived`), which eess-ts
  can ask too ([bug 0834](../0834-eess-ts-keeps-a-tsconfigs-options-past-an-edit-of-what-it-extends.md)). A stamp's times are `[seconds, nanoseconds]`
  and its inode and device decimal strings, so a JavaScript host writes each exactly; `Fingerprint::seen` is on
  clippy's list of disallowed calls, as every other way to the door is (the architecture review's re-check, N1 to N3).
- **The host never trusts unasked.** `Project.fresh()` derives again on anything but `{"holds": true}`, and derives the
  roots again where the project's folder resolves elsewhere.
- **The enforcement review's re-check** found three more ways a held `Project` differed, each fixed and red first:
  the environment's paths are stamped after its interpreter ran, so each is stamped with its times (`listed`) and a
  change in that gap is too young to vouch for it (its N1); `Rule.request()`, from which every verdict is judged, asks
  `fresh()` first (its N2); and each link the collection walk or a `**` glob meets is stamped itself and through to its
  target before it is classified (its N3).
- **Narrowed to what stamps can bound** (decided after the enforcement review's second re-check, which found
  `sitecustomize.py` and the modules a `.pth` import line runs read by the interpreter and never stamped, a false green,
  and a `testpaths` `**` glob through a link, another): the roots stay held by their stamps, since eess-py's own code
  reads every root input, except where a `testpaths` `**` glob crosses a link (`glob.iglob` follows links; the stamps
  list nothing under one), which makes the roots never held (`Read.unbounded`): derived again for each rule, as pytest
  would read them. The interpreter's environment is never held across rules: its derivation runs code no stamp can bound
  (`site`, `sitecustomize`, `.pth` import lines and what they import, the standard library), so it is read again at each
  rule, but once in one run of `eess check` (`one_run()`), as one tool run reads its inputs once. The environment's
  stamps, and what only they needed, are removed.
- eess-binding declares a minor release (a new operation), and eess-py pins the binding's version exactly.

## Verification

- Red first, through `rule.check()` on a held `Project` against a fresh one, each green after
  (`packages/py/tests/test_held_reads.py`):
  - `test_a_probed_file_removed_where_its_folder_is_not_listed_is_read_again` (P1, B1)
  - `test_a_folder_made_where_none_was_is_read_again` (P2, a false green)
  - `test_a_configuration_that_is_a_link_retargeted_is_read_again` (P9)
  - `test_a_cleared_handle_never_vouches_for_what_it_did_not_see` (P7)
  - `test_the_working_directory_moved_to_another_project_is_read_again` (P3). [Bug 0965](./0965-an-eess-py-rule-follows-the-process-to-another-folder.md)
    decided otherwise on 2026-12-23: a held project that answers for the folder the process has moved to is a rule that passes on a tree its author did not name, and
    any thread can move the process. It answers for the folder it was made in now, and the test in this one's place says both halves
    (`test_a_held_project_answers_for_its_own_folder_and_a_new_one_for_the_folder_it_is_made_in`). A change under that folder is read again as before
  - `test_a_root_that_is_a_link_retargeted_is_read_again` (P3b)
  - `test_a_folder_a_pth_file_names_made_after_the_read_is_read_again` (P4, F5)
  - `test_a_derivation_the_engine_cannot_be_asked_about_is_made_again` (C2, F1)
  - `test_a_folder_a_pth_file_names_made_while_the_interpreter_runs_is_read_again` (the re-check's N1)
  - `test_a_rules_request_is_never_served_from_a_derivation_that_no_longer_holds` (its N2)
  - `test_a_collected_link_whose_target_is_removed_is_read_again` (its N3)
  - `test_a_sitecustomize_edited_in_place_is_read_again` (its second re-check's R1b, a false green)
  - `test_a_testpaths_glob_through_a_link_is_derived_as_pytest_reads_it` (its R2, a false green)
  - `test_one_eess_check_reads_each_environment_once_and_a_held_project_each_rule` (the run's one read)
- The engine's side: `derived.rs`'s tests (each kind of change told; a young stamp never holds, however late it is
  asked; one path with two stamps, or a derivation said torn, never holds; a request that is not one refused by name),
  the kernel's `what_a_host_saw_holds_by_the_doors_own_rule`, and the seam's schema test with a valid and a malformed
  `derived` request.
- Sabotage: 11 rows (12 since the move) in `native/crates/eess-py-native/tests/sabotage.py` for the kernel's `derived.rs` and `Fingerprint::seen`, 11 of
  11 red. On the host, which has no matrix, each break run once against its tests and red: the folder check dropped
  (P3, P3b), a decline trusted (C2), the stamps not kept (P1, P2, P9), the `.pth` folders not named (P4), a folder probe
  unstamped (P2).
- The cold first run of the trial's 13 rules, as [bug 0831](./0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)
  measured it (install, then `eess check` at once, five alternating rounds against `df6b2909`, load 1.7 to 1.9 on 12
  cores, the same findings): without bytecode compiled, 1.39–1.78 s CPU before and 1.65–1.83 s after; with
  `--compile-bytecode`, 1.36–1.46 s and 1.59–1.65 s. The gap is about 0.2 s, against 0.12 s after the split of [bug 0831](./0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md) alone. One
  counted cold run: the roots derived once (0.044 s), the environment 13 times (0.223 s), 24 `derived` asks (0.020 s),
  the engine's 13 requests 1.31 s. The whole run lies inside the two seconds after the install, and a young site folder
  now never vouches for the environment, not even at the first ask (the lax first ask, which this bug removes, trusted
  it there). Below that would need the racily-clean rule to compare what a young path holds, as git does for a racy
  entry: a design of the kernel's, not made here.
