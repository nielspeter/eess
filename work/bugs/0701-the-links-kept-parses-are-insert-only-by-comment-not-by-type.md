# Bug 0701: the link's kept parses are insert-only by comment, not by type

## Status

- **State:** Draft — found by the testing review of [bug 0699](./fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s fix.
- **Severity:** Low — nothing breaks the invariant today; a future change that does would leave the link
  over its memory bound, silently.
- **Origin:** self-found · review of [bug 0699](./fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s fix (2026-12-14).
- **Reported:** 2026-12-14

## Symptom

None today. [Bug 0699](./fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)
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

- [ ] The kept parses' type offers no removal and no replacement outside the trim.
- [ ] The suites of `eess-md-native` and `eess-seam` pass.

Deferred: none
