# Bug 0697: the byte-order-mark fix's changelog entry does not name the tree's offsets, and does not mark the break

## Status

- **State:** Draft — reproduced 2026-12-14 on `main` at a99a07e7 through the public eess-md entry; no red
  test yet. Record only.
- **Severity:** Low — the offsets are right now and were wrong before; but a caller who had corrected
  for the old ones reads every offset of such a document one character late after upgrading, with
  nothing in the changelog naming the data that moved.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14), whose test of a
  document opening with a byte order mark failed until its own correction was removed; verified against
  this repository's build and re-sourced to its own example before filing.
- **Reported:** 2026-12-14

## Symptom

In a document that opens with a byte order mark (U+FEFF), eess-md 1.0.0's `doc.root` (the mdast tree
handed to a caller) gives each node's `position.start.offset` and `position.end.offset` counting the
mark; 0.19.0 gave them one less. The columns did not move. The changelog's entry
(`packages/md/CHANGELOG.md:98`) says "every offset counts the mark", then names a task box, a link's
text and the place a fix is written; it never names the tree's `position`, and it is not marked
**Breaking**, though it changes data an adopter reads.

| the document        | the link's `position` offsets | its columns |
| ------------------- | ----------------------------- | ----------- |
| `[a](b.md)\n`       | 0 to 9                        | 1 to 10     |
| `\uFEFF[a](b.md)\n` | 1 to 10 (0 to 9 on 0.19.0)    | 1 to 10     |

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs`:

```js
import { corpusFromText } from './packages/md/dist/index.js'
for (const text of ['[a](b.md)\n', '\uFEFF[a](b.md)\n']) {
  const doc = corpusFromText({ 'x.md': text, 'b.md': '# B\n' })
    .documents()
    .find((d) => d.relPath === 'x.md')
  const { start, end } = doc.root.children[0].children[0].position
  console.log(JSON.stringify(text.slice(0, 1)), start.offset, end.offset, start.column, end.column)
}
```

## Root cause

[Bug 0669](./fixed/0669-a-byte-order-mark-puts-every-source-slice-one-character-early.md)'s fix made one
owner of the offsets, "the hand-off tree counts the mark, so every slicing site reads offsets that name
its place in the text". The tree's offsets moving is that fix, intended. The changelog entry described
what eess-md reads at an offset, not the tree it hands out, and its changeset did not mark the change
to the tree as a break.

## Fix

Not designed. The next release's changelog and RELEASING.md's list of breaks can name `doc.root`'s
`position.*.offset` in a document opening with the mark, and what a caller that corrected for it does
(remove the correction). Whether a change to handed-out data a caller can correct for is a break that
must be marked is the release lane's rule to state.

## Verification

- [ ] Red first: a test that pins the tree's offsets in a document opening with the mark (1 to 10 for
      the link above), so a change is seen.
- [ ] The next eess-md release's changelog names the tree's offsets.
- [ ] `npm run validate` green.

Deferred: none
