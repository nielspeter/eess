# [Bug 0707](./0707-eess-md-parses-again-a-document-it-holds.md): eess-md parses again a document it holds

## Status

- **State:** Draft — measured by [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md), 2026-12-14.
- **Severity:** Medium — answers are right; a call that reads a held document's tree parses the
  document again: the first `#fragment` link into a 1.37 MB document costs 65.5 ms, and
  `collectMentions` 1.6 to 1.8 ms a call where 0.19.0 took 55 to 65 µs.
- **Origin:** self-found · [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14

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

Read what a call needs while the tree exists, and keep it with the document: its anchor source at load
(prototyped in [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md): about 15 lines; load time unchanged within noise), and the phrasing
`collectMentions` scans, read once per document. Keep compiled patterns per handle by source and
flags, under a bound. The rule path's kept phrasing is built with the document's text as source and the
call's without it (`findMentions(root, pattern, undefined)`), so it is shared only where a differential
shows they answer alike.

## Verification

- [ ] Red first, on a count through `@nielspeter/eess-md`'s entry: a held document is parsed once, by
      its load, whatever is asked of it after (the engine's parse counter, `op: "parses"`).
- [ ] Every answer as before, compared whole: `resolveLink` on this repository's links;
      `collectMentions` on every document.
- [ ] The engine's memory for the kept headings measured, and the times before and after.

Deferred: none
