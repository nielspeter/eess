# Bug 0718: the kernel's trim_grown leaves its invariant to each caller

## Status

- **State:** Fixed — 2026-12-14, on `fix/0718-a-kernel-bounded-map`: the kernel owns the bounded map
  a link or a handle keeps (a read, a keep, a replace and the trim), and eess-md's kept parses and
  eess-ts's held files keep through it; `trim_grown` is the map's own.
- **Severity:** Low — both callers hold it today; a third that does not would keep its map over its
  memory bound, silently.
- **Origin:** self-found · architect review of [bug 0701](./0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md) (2026-12-14).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

None today. `Arrivals::trim_grown` (`native/crates/eess-kernel-native/src/bounded.rs:65`) is correct only
for a map its owner grows and never replaces into. eess-md holds that by a type ([bug 0701](./0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md),
`KeptParses`); eess-ts's held files ([bug 0703](./0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md), `HeldFiles`) by a flag that forces a whole walk
after a replacement.

## Fix

`BoundedMap<V>` (`native/crates/eess-kernel-native/src/bounded.rs:146`) holds its map, its `Arrivals`,
the weight of an entry (given once, to `BoundedMap::new`) and the keys replaced since the last trim. It
offers `get`, `keep` (kept only where the key is absent), `replace`, `trim`, `len`, `is_empty` and
`walks`: its fields are private, it hands out no `&mut` to an entry, and its only `&mut self` methods
are `keep`, `replace` and `trim`. A trim after keeps alone is `trim_grown`'s, which skips the walk that
would remove nothing ([bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s
saving). A `replace` over a kept key marks it, and the trim forgets that it arrived: the key arrives
again, so the request that brought the replacement in does not lose it, and the map then holds more
keys than it knows, so the trim walks it whole. `Arrivals::trim_grown` is private to the module now:
the map is its one caller. `Arrivals::trim`, right for any map, stays public for the maps of projects
eess-ts's and eess-crossvalidate's handles trim. One invariant is still the caller's, and is stated on
`BoundedMap::new`: an entry weighs the same for as long as it is kept (both weights are of a text's
and a path's length).

- **eess-md** (`native/crates/eess-md-native/src/cmd/loaded.rs`): `KeptParses` wraps a
  `BoundedMap<Parsed>` weighed by its text's length and keeps its `get`, `keep`, `len` and `trim`
  (no `replace`: a kept parse is never replaced, [bug 0701](./0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md));
  `trim` takes the bound alone, and `walks` replaces the link's own `Arrivals` (`cmd/serve.rs`).
- **eess-ts** (`native/crates/eess-ts-native/src/called/files.rs`): `HeldFiles` keeps one entry per
  file (by its realm and number) holding the version kept and the file, where it kept one per file and
  version beside a map of each file's version, its own `Arrivals` and a `replaced` flag. Another
  version sent is a `replace` of the file's entry; a version not kept is answered as missing, as
  before. Before, a new version was a new key: the old version's entry left in `receive`, its key
  left the arrival order at the next trim's walk, and the new key arrived. Now the file's key arrives
  again. The order is the same but in two cases, neither of which eess-ts's host sends:
  1. the files arriving since one trim sort by realm and number where they sorted by realm, number
     and version, which differ only where a realm holds a NUL character (the host's realm is a UUID,
     `HELD_REALM`, `packages/ts/src/native-call.ts`);
  2. an older version sent again after a later one within one call took back its key's first
     arrival, and the trim after that call could let it go, against the module's own rule that an
     entry the last request brought in stays; now it arrives again and stays
     (`a_version_sent_again_after_a_later_one_is_kept_by_the_next_trim`). The host's versions only
     grow (`packages/ts/src/native-call.ts:114`).

  The recorded cases are unchanged (below).

The diagram is unchanged: `docs/architecture.mmd` depicts the classes of `packages/core/src`
(`scripts/check-crossval.mjs` binds it to that scope), and the native kernel's types, `Arrivals`
among them, are not in it.

## Verification

- [x] Both dialects keep through it; nothing outside it removes or replaces an entry: `KeptParses`
      and `HeldFiles` hold a `BoundedMap` and no map or `Arrivals` of their own, and `trim_grown` is
      private to `bounded.rs`.
- [x] Kernel unit tests for the map (`native/crates/eess-kernel-native/src/bounded.rs`), each broken by
      hand once and seen red, then restored (the matrix run again after the review, 200 s):
  - keep never replaces: `a_bounded_maps_keep_never_replaces`, red with `keep` made a plain insert;
  - a trim after keeps alone skips the walk where nothing arrived, walks on an arrival, and removes the
    earliest over the bound: `a_bounded_map_after_keeps_alone_is_walked_only_when_it_grew_or_is_over_its_bound`,
    red with that trim walking every time, with it removing nothing, and with `trim_grown`'s count of
    keys left out of its skip;
  - a replace makes the next trim walk the whole map, so a heavier replacement is trimmed for, and the
    replaced key arrives again after the keys kept before it:
    `a_replace_makes_the_next_trim_walk_the_whole_map` and
    `a_replaced_key_arrives_after_the_keys_kept_before_it`, each red with `replace` not marking the
    key and with the trim not forgetting that a replaced key arrived (and, in eess-ts,
    `a_replaced_version_is_trimmed_by_a_whole_walk` and
    `a_version_sent_again_after_a_later_one_is_kept_by_the_next_trim`);
  - nothing in the type lets a caller remove an entry: four `compile_fail` doctests on `BoundedMap`,
    written from the lines of two doctests beside them that compile, each red with one door opened: a
    `pub fn remove`, the map's field made public, a `pub fn get_mut`, and `Arrivals::trim_grown` made
    public. A `compile_fail` passes on any error, so each pins the door it names, not every door; the
    type's claim is its private fields and its three `&mut self` methods.

- [x] No change in behaviour: the suites of `eess-kernel-native`, `eess-md-native`, `eess-ts-native`
      and `eess-seam`, recorded cases included, with `EESS_ROOT` at stock eess 8595143: 1,030 passed,
      0 failed, 0 ignored (916 s, machine load 20 to 33), and after the review 1,035 (651 s; the five more
      are the tests and doctests it added). Among them, unchanged:
      `a_kept_parse_is_never_replaced`, `the_bound_lets_the_earliest_files_go`,
      `a_replaced_version_is_trimmed_by_a_whole_walk`,
      `a_call_that_reads_no_text_is_not_followed_by_a_walk_of_what_the_link_keeps` and the seam's
      `held_files` tests.
- [x] The costs, `main` at b8c47376 against this branch after its review, each built with
      `npm run build:native` and chosen by `EESS_BINDING_PATH`, five runs each, interleaved, Linux,
      Node 24, machine load 5 to 7, µs a call, minimum and median:

      | case                                                                      | before: min | median | after: min | median |
      | ------------------------------------------------------------------------- | ----------: | -----: | ---------: | -----: |
      | `resolveLink`, this repository's Markdown (9,821 links), the corpus alone |         2.1 |    2.2 |        2.1 |    2.4 |
      | the same, a 3,000-document corpus held too                                |         1.8 |    1.9 |        1.9 |    2.1 |
      | `getElementName`, 300 calls, the smallest file with a function (44 ch.)   |        18.0 |   19.0 |       17.7 |   18.4 |
      | the same, the largest (137,056 ch.)                                       |        17.6 |   17.9 |       17.5 |   19.1 |

      The first two are [bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s
      case (its table measured 331 µs a call with the 3,000-document corpus held while the link walked
      every parse after each call): a call that reads no new text costs the same with or without what
      else the link keeps, so its walk is still skipped. The last two are
      [bug 0703](./0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)'s held-file call,
      unchanged. The differences are within each column's spread (2.1 to 2.5, 17.5 to 21.3). The fix
      before its review, timed eight runs each at load 21 to 28, agreed as well (minimums 2.4, 1.9, 17.6
      and 17.4 against main's 2.4, 2.1, 19.0 and 18.5; the medians moved with the load).

- [x] The gates on the reviewed state, each green: `cargo fmt --check --all`; the workspace's clippy
      with `-D warnings` (70 s); `native/code-quality/run.sh report` then `check` (none above the
      baseline, none to lower); `check:corpus`, `check:ledger`, `check:crossval` and `check:release`
      (`EESS_RELEASE_BASE=origin/main`); eess-ts's docs link test.

- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none. The testing review found that no test sends a held file's second version through the seam, a gap older than this fix: [bug 0722](../0722-no-test-sends-a-held-files-second-version-through-the-seam.md).
