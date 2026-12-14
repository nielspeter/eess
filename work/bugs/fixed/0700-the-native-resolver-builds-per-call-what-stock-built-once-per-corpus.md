# Bug 0700: the native resolver builds per call what stock built once per corpus

## Status

- **State:** Fixed — 2026-12-14, on the branch `bugs/eess-1.0-adopter-findings`: a held corpus keeps the
  index of its documents by path and its documents' anchor sets for every judgement of it, as stock kept
  them.
- **Severity:** Medium — the answers are right, but each resolution rebuilt a map of every document of
  the corpus, and a link with a `#fragment` rebuilt its target's whole anchor set: up to 1.6 ms a call.
- **Origin:** self-found · measuring [bug 0698](../0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)
  (2026-12-14).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

In the engine alone (the host's captured requests replayed into the seam's `Engine`, no Node), the
links of this repository's Markdown that carry a `#fragment` (58) cost about 1,630 µs a call on every
pass, the anchor set of the target built again each time; after the fix the first pass builds each set
once and later passes cost 12 to 13 µs. And each resolution made a map of every document of the corpus:
with `corpusFromText` corpora of one shape, a call cost 57 µs at 11 documents and 292 µs at 3,001, the
map a part of that growth, [bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s
walk the rest.

## Reproduction

Through the link as the seam drives it: hand over a corpus whose `a.md` links to `b.md#part`, and
resolve that link three times. The test is
`cmd::serve::tests::a_documents_anchors_are_built_once_for_every_call_into_it` in
`native/crates/eess-md-native/src/cmd/serve.rs`: three anchor sets built where one belongs, before the
fix (`resolve::anchor_sets_built`, a count per thread).

## Root cause

Stock built, once per corpus, the index of its documents and its folders (`indexesOf`,
`packages/md/src/model/resolve-link.ts` at 8595143) and each document's anchor set per anchor rule
(`anchors.ts`' cache by rule and document). The native resolver is made for each call
(`MdCorpus::resolver`), and it built its documents map there (`resolve::Corpus::with_sets`) and kept
anchor sets in a map of its own (`resolve::Corpus::anchors`), both dropped when the call ended. The
held corpus kept only its file sets (`file_sets`, finding 5946).

## Fix

- The resolver reads a held corpus's documents through the index the corpus already keeps (`by_rel`):
  `Documents::Kept` (`native/crates/eess-md-native/src/resolve.rs:1026`), the per-call map
  (`Documents::Made`) only for a corpus made for one call. On a path two documents share, the later one,
  as either map keeps.
- A held corpus keeps its loaded documents' anchor sets by rule and path (`KeptAnchorSets`,
  `native/crates/eess-md-native/src/resolve.rs:944`; held in `link_rule.rs:80`, handed to the resolver at
  `link_rule.rs:523`), only for eess-md's own rules: `Rule::Host(n)` names a caller's rule by its index
  in one judgement, which the next reuses, and a file read from disk may change, so both stay per call.
- An anchor set is shared as an `Arc`, read and kept behind a `Mutex` (a poisoned lock keeps nothing and
  builds again).

## Verification

- [x] Red first, through the link: `a_documents_anchors_are_built_once_for_every_call_into_it` built three
      sets where one belongs; green after the fix.
- [x] A kept resolver answers as one made for the call: the existing resolve test that compares them
      (`resolve.rs`, the made and the held corpus on six URLs) now builds its held one with the kept
      documents index too.
- [x] The suites of `eess-md-native` and `eess-seam` pass but for their tests that need stock eess,
      which fail the same way on `main` at a99a07e7.
- [x] The time per call measured before and after (above).

Deferred: none
