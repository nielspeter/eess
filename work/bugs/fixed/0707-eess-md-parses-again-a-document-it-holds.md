# [Bug 0707](./0707-eess-md-parses-again-a-document-it-holds.md): eess-md parses again a document it holds

## Status

- **State:** Fixed — 2026-12-14, on `perf/held-texts-parsed-once`: a document's anchors are read at
  load, and `collectMentions` reads a loaded document's running text once and compiles a pattern once.
- **Severity:** Medium — answers are right; a call that reads a held document's tree parses the
  document again: the first `#fragment` link into a 1.37 MB document costs 65.5 ms, and
  `collectMentions` 1.6 to 1.8 ms a call where 0.19.0 took 55 to 65 µs.
- **Origin:** self-found · [spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

- **The first fragment link into a document.** On this repository's Markdown (733 files), 13 first
  resolutions of a `#fragment` into a large document cost over 1 ms each, about 95 ms of a first pass's
  95 to 110 ms of resolution: `../BUGS.md#when-is-a-bug-fixed` 65.5 ms, a link into
  `docs/markdown.md` (143 kB) 15.2 ms. Later resolutions into the same document are cheap.
- **`collectMentions`**, one call per corpus document: 1,609 to 1,789 µs (0.19.0: 54.9 to 65.0); per
  ten-line document 159 to 184 µs (4.3 to 5.0).

## Reproduction

```js
import { corpus, links, resolveLink } from '@nielspeter/eess-md'
const c = corpus({ cwd: '.', roots: ['work/**/*.md'] })
const l = links(c)
  .select({ label: 'l', identify: (x) => ({ name: x.url, file: x.doc.file, line: x.line }) })
  .elements.find((x) => x.url === '../BUGS.md#when-is-a-bug-fixed')
for (const i of [1, 2]) {
  const t = process.hrtime.bigint()
  resolveLink(l, c)
  console.log(i, Number(process.hrtime.bigint() - t) / 1e6, 'ms')
}
```

## Root cause

A loaded corpus drops each document's tree once its readings are made (`Parsed::read`,
`doc.lighten()`, `native/crates/eess-md-native/src/link_rule.rs:247`). Whatever reads the tree later
parses the text again (`Doc::root`, `native/crates/eess-md-native/src/links.rs:294`):

- the anchors of a fragment's target (`resolve::anchor_source`), once per document of a held corpus;
- `collectMentions`, on every call (`tree_once`, `native/crates/eess-md-native/src/calls.rs:415`),
  which also compiles its pattern again on every call (`Pattern::new`, `eess-md-native/src/calls.rs:428`: 61 to 70 µs).

## Fix

- **Anchors at load.** `Parsed::read` reads the document's anchor source while its tree exists and
  keeps it with the parse, counted in the parse's weight (`AnchorSource::weight`); a held corpus is
  handed it (`native/crates/eess-md-native/src/link_rule.rs`). Measured, a fresh process's first pass of
  `resolveLink` over this repository's 9,640 links: 407 to 444 ms before, 322 to 332 ms after; later
  passes unchanged (271 to 292 ms).
- **`collectMentions`.** A loaded corpus keeps each document's running text as the call scans it, read
  from its tree the first time a call asks and freed with the corpus (`Loaded::phrasing`,
  `native/crates/eess-md-native/src/cmd/loaded.rs`); not on the parse, whose weight the link's bound
  counts. A compiled pattern is kept by its source and flags, at most 256 (`compiled`,
  `native/crates/eess-md-native/src/calls.rs`); one that does not compile is an error each time.
  Measured over this repository's 733 documents: 1,622 to 1,698 µs a call before, 69 to 70 µs on a
  document asked before (0.19.0: 56 to 81 µs). The first call on a document still parses it, about
  1.4 ms: the corpus drops its trees at load, which keeps its memory at about 60% of 0.19.0's.

## Verification

- [x] Red first, through the link as the seam drives it, each sabotaged on this branch and red:
      `cmd::serve::tests::a_documents_anchors_are_read_at_load` (no anchor source read at load, before
      the fix), `cmd::serve::tests::a_loaded_documents_running_text_is_read_once_for_every_mention_call`
      and `calls::tests::a_pattern_is_compiled_once`; the kept phrasing, the kept pattern and the
      anchors at load each removed by hand: each test red.
- [x] Every `collectMentions` answer on this repository's 733 documents, two passes, identical to
      eess-md 0.19.0's, compared whole; `resolveLink`'s answers are covered by the recorded cases in CI.
- [x] The kept headings' memory is counted in each parse's weight, which `weight::tests` checks; the
      times before and after (above).

Deferred: none
