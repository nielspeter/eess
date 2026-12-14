# Bug 0709: a links select writes each link's document and block again

## Status

- **State:** Fixed — 2026-12-14, on `perf/links-select-tables`: a links selection is written as tables,
  each document, block, block path and section path once, and its elements are rebuilt by the host.
- **Severity:** Medium — answers are right; a `links(c).select()` of this repository's 9,640 links
  answers 7.5 MB and costs 174 to 185 ms (0.19.0: 114 to 123 ms), and a repeated select 143 to 180 ms
  (0.19.0: 2 to 9 ms). It is the largest part of an adopter's rule left after
  [bug 0698](./0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md).
- **Origin:** self-found · [spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

The answer line is 781 bytes a link: each link's `doc` (`{ $document, file, frozen }`) 32%,
`blockPath` 21%, `block` 20%, `sectionPath` 14%, for 733 documents, 5,773 blocks and 3,130 section
paths. The engine takes 86 to 88 ms to build and write it; the host parses it, rebuilds every view and
writes each view back to JSON.

## Reproduction

```js
import { corpus, links } from '@nielspeter/eess-md'
const c = corpus({ cwd: '.', roots: ['**/*.md'] })
for (const i of [1, 2, 3]) {
  const t = process.hrtime.bigint()
  links(c).select({
    label: 'l',
    identify: (l) => ({ name: l.url, file: l.doc.file, line: l.line }),
  })
  console.log(i, Number(process.hrtime.bigint() - t) / 1e6, 'ms')
}
```

## Root cause

The select's answer writes every element whole, its document, block and paths with it, though the host
builds one object per document and block from them (`documentsIn`). The host then counts alike
elements by writing each view back to JSON (`views.map((v) => JSON.stringify(v))`,
`packages/md/src/native-collect.ts:866`).

## Fix

Designed and prototyped by a time-boxed spike (2026-12-14, its report kept with the working files; its
numbers below). The engine answers a links selection as tables (`selectTables`, `select_tables` in
`native/crates/eess-md-native/src/queries.rs`): each document, block, block path and section path once,
interned by value, and each link a row naming them by place, its identity its document's place in the
corpus and its own place among that document's links; it counts alike rows itself, on the same key, so
no view is written back to text. The host rebuilds each link in eess-md's key order, with its own copies
of its block, block path and section path (`selectByTables`, `packages/md/src/native-collect.ts`), and
reads a token's answer on a selected link by that identity (`selectedWith`), which two answers over one
held corpus agree on: the corpus's population and order are fixed for its life, and a token's selection
is the selection's own steps with the token added. No hash: a collision would answer one link for
another, silently. The recorded cases' path (`link_view`) is unchanged.

Measured, this repository's 9,640 links: the answer 7.1 MB → 2.3 MB; a select 174 to 213 ms → 45 to 52
ms, first or repeated (0.19.0: 126 to 133 first, 2 to 11 repeated from its own caches). Every selected
link equal to 0.19.0's, compared whole. Keeping a repeated selection with the corpus (the spike measured
10 to 16 ms a repeat for about 4.6 MB held per corpus and plan, and 25 ms more on a first select) is a
kept answer, not built here: the budget's decision
([spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md)).

**No token reaches a selected link's identity today:** `inDocuments(p)` and `inSections(p)` answer
through the document's own path, and every other eess-md token asked of a link is declined by the engine.
The identity and the alike count are therefore pinned at the engine (below), and the first token that
answers on a link's selection brings a test of its own through the entry.

## Verification

- [x] Red first, at the engine through the link as the seam drives it:
      `cmd::serve::tests::a_links_selection_as_tables_is_the_selection_written_whole` (every row, read
      back through the tables, equal to the view `select` writes; each document and block once; each
      row its own identity; alike exactly where views are equal, with alike links in the fixture).
- [x] Every selected link of this repository's 9,640 equal to eess-md 0.19.0's, compared whole; eess-md's
      suite (1,267 tests) passes.
- [x] The time and the answer's size before and after (above).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
