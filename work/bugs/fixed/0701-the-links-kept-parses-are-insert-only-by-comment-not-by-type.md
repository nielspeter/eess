# Bug 0701: the link's kept parses are insert-only by comment, not by type

## Status

- **State:** Fixed — 2026-12-14, on `bugs/after-1.0.1`: the kept parses are a type that only reads and
  keeps, and lends its map to the trim alone.
- **Severity:** Low — nothing breaks the invariant today; a future change that does would leave the link
  over its memory bound, silently.
- **Origin:** self-found · review of [bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s fix (2026-12-14).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

None today. [Bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)
made the link skip its walk when the map of parses it keeps has as many entries as the walk last left
and was within its bound (`Arrivals::trim_grown`, `native/crates/eess-kernel-native/src/bounded.rs:65`).
That is exact only while entries are inserted and never removed or replaced between trims.

## Reproduction

A change that, within one request, removes one kept parse and inserts another (a heavier one) keeps the
count equal: `trim_grown` then skips every later trim until another parse arrives, and the link holds
more text than `PARSED_TEXT_AT_MOST` for as long. No test can catch the change before it is written.

## Root cause

The kept map is a plain `HashMap<String, Parsed>` (`type Kept`, `native/crates/eess-md-native/src/cmd/serve.rs:40`),
handed as `&mut` to `loaded::load` and `loaded::prose`; every write today is an insert of a new key
(`serve.rs`' `given` and `documents`, `loaded.rs`' `parses` and `prose`), which the doc comments of
`Link::trim` and `trim_grown` state and nothing enforces.

## Fix

A type for the kept parses that offers only a read and an insert of a key not yet kept, and lends its
map to the trim alone, so the invariant holds by construction; the callers and their tests (about
fifteen sites, most in `loaded.rs`' tests) take it in place of the `HashMap`.

## Verification

- [x] The kept parses' type offers no removal and no replacement outside the trim: `KeptParses`
      (`native/crates/eess-md-native/src/cmd/loaded.rs`) keeps its map private and offers `get`,
      `keep` (kept only where none of that text is), `len` and `trim`, which lends the map to
      `Arrivals::trim_grown`; the link (`cmd/serve.rs`), `load`, `prose` and their tests take it in
      place of the `HashMap`. `prose`'s plain insert is now `keep`.
      The unit test `a_kept_parse_is_never_replaced` in that file: red with `keep` made a plain
      insert.
- [x] The suites of `eess-md-native` and `eess-seam` pass, the recorded cases with stock eess present.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
