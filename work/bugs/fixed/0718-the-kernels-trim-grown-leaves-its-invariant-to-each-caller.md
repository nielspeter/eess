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

`BoundedMap<V>` (`native/crates/eess-kernel-native/src/bounded.rs:109`) holds its map, its `Arrivals`,
the weight of an entry (given once, to `BoundedMap::new`) and the keys replaced since the last trim. It
offers `get`, `keep` (kept only where the key is absent), `replace`, `trim`, `len`, `is_empty` and
`walks`; nothing else reaches the map. A trim after keeps alone is `trim_grown`'s, which skips the walk
that would remove nothing ([bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s
saving). A `replace` over a kept key marks it: the next trim walks the whole map (`Arrivals::trim`),
and the replaced key arrives again there, so the request that brought the replacement in does not lose
it. `Arrivals::trim_grown` is private to the module now: the map is its one caller. `Arrivals::trim`,
right for any map, stays public for the maps of projects eess-ts's and eess-crossvalidate's handles
trim.

- **eess-md** (`native/crates/eess-md-native/src/cmd/loaded.rs`): `KeptParses` wraps a
  `BoundedMap<Parsed>` weighed by its text's length and keeps its `get`, `keep`, `len` and `trim`;
  `trim` takes the bound alone, and `walks` replaces the link's own `Arrivals` (`cmd/serve.rs`).
- **eess-ts** (`native/crates/eess-ts-native/src/called/files.rs`): `HeldFiles` keeps one entry per
  file (by its realm and number) holding the version kept and the file, where it kept one per file and
  version beside a map of each file's version, its own `Arrivals` and a `replaced` flag. A later
  version is a `replace` of the file's entry; a version not kept is answered as missing, as before.
  Before, a new version arrived under a new key and the old key left at the trim's walk; now the
  file's key arrives again: the same order, but that the files arriving in one request sort by realm
  and number where they sorted by realm, number and version. The two differ only where one key's
  realm holds a NUL character; the host's realm is a UUID (`HELD_REALM`, `packages/ts/src/native-call.ts`).

The diagram is unchanged: `docs/architecture.mmd` depicts the classes of `packages/core/src`
(`scripts/check-crossval.mjs` binds it to that scope), and the native kernel's types, `Arrivals`
among them, are not in it.

## Verification

- [x] Both dialects keep through it; nothing outside it removes or replaces an entry: `KeptParses`
      and `HeldFiles` hold a `BoundedMap` and no map or `Arrivals` of their own, and `trim_grown` is
      private to `bounded.rs`.
- [x] Kernel unit tests for the map (`native/crates/eess-kernel-native/src/bounded.rs`), each broken by
      hand once and seen red, then restored: `a_bounded_maps_keep_never_replaces` (red with `keep` made
      a plain insert); `a_bounded_map_after_keeps_alone_is_walked_only_when_it_grew_or_is_over_its_bound`
      (red with the keeps-only trim walking every time, and with it removing nothing);
      `a_replace_makes_the_next_trim_walk_the_whole_map` (red with `replace` not marking the key, and
      with a replaced key not arriving again); the two `compile_fail` doctests on `BoundedMap` (each
      red with a `pub fn remove` added, and with the map's field made public), beside a doctest that
      compiles from the same lines.
- [x] No change in behaviour: the suites of `eess-kernel-native`, `eess-md-native`, `eess-ts-native`
      and `eess-seam`, recorded cases included, with `EESS_ROOT` at stock eess 8595143: 1,030 passed,
      0 failed, 0 ignored (916 s, machine load 20 to 33). Among them, unchanged:
      `a_kept_parse_is_never_replaced`, `the_bound_lets_the_earliest_files_go`,
      `a_replaced_version_is_trimmed_by_a_whole_walk`,
      `a_call_that_reads_no_text_is_not_followed_by_a_walk_of_what_the_link_keeps` and the seam's
      `held_files` tests.
- [x] The costs, `main` at b8c47376 against this branch, each built with `npm run build:native` and
      chosen by `EESS_BINDING_PATH`, eight runs each, interleaved, Linux, Node 24, machine load 21 to
      28 (two other builds beside it), µs a call, minimum and median:

      | case                                                                      | before: min | median | after: min | median |
      | ------------------------------------------------------------------------- | ----------: | -----: | ---------: | -----: |
      | `resolveLink`, this repository's Markdown (9,813 links), the corpus alone |         2.4 |    7.7 |        2.4 |    7.6 |
      | the same, a 3,000-document corpus held too                                |         2.1 |    5.9 |        1.9 |    6.6 |
      | `getElementName`, 300 calls, the smallest file with a function (44 ch.)   |        19.0 |   63.5 |       17.6 |   55.6 |
      | the same, the largest (137,056 ch.)                                       |        18.5 |   70.6 |       17.4 |   60.9 |

      The first two are [bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s
      case (its table measured 331 µs a call with the 3,000-document corpus held while the link walked
      every parse after each call): a call that reads no new text still costs the same with what else
      the link keeps, so its walk is still skipped. The last two are
      [bug 0703](./0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)'s
      held-file call, unchanged. The medians move with the load; the minimums agree.

- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
