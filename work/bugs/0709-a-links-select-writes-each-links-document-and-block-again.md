# Bug 0709: a links select writes each link's document and block again

## Status

- **State:** Draft — measured by [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md), 2026-12-14.
- **Severity:** Medium — answers are right; a `links(c).select()` of this repository's 9,640 links
  answers 7.5 MB and costs 174 to 185 ms (0.19.0: 114 to 123 ms), and a repeated select 143 to 180 ms
  (0.19.0: 2 to 9 ms). It is the largest part of an adopter's rule left after
  [bug 0698](./fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md).
- **Origin:** self-found · [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14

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

Write a selection's documents, blocks and section paths once, as tables its elements name by index, and
count alike elements by those indices. Keeping a selection between repeated selects of one held corpus
and plan is a kept answer, built with the budget's kept-answers mechanism
([spike 0702](../spikes/0702-what-a-function-called-outside-a-rule-costs.md)'s review), not here.

## Verification

- [ ] Red first, on a count: a select's answer holds each document and block once.
- [ ] Every selected element as before, compared whole, on this repository's links and the recorded
      cases; the alike-count as before.
- [ ] The time and the answer's size before and after.

Deferred: none
