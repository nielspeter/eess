# Bug 0697: the byte-order-mark fix is filed as not breaking, and nothing names the tree's offsets

## Status

- **State:** Draft — reproduced 2026-12-14 on `main` at a99a07e7 through the public eess-md entry, and on the
  published 0.19.0 and 1.0.0. Record only.
- **Severity:** Low — the offsets are right now and were wrong before; but a caller who had corrected for
  the old ones reads every offset of such a document one character late after upgrading, and the release
  told it the change was not breaking.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14), whose test of a
  document opening with a byte order mark failed until its own correction was removed (as reported);
  verified against this repository's build and re-sourced to its own example before filing.
- **Reported:** 2026-12-14

## Symptom

In a document that opens with a byte order mark (U+FEFF), eess-md 1.0.0's `doc.root` (the mdast tree
handed to a caller) gives each node's `position.start.offset` and `position.end.offset` counting the
mark; 0.19.0 gave them one less. The columns did not move.

| the document        | the link's `position` offsets | its columns |
| ------------------- | ----------------------------- | ----------- |
| `[a](b.md)\n`       | 0 to 9                        | 1 to 10     |
| `\uFEFF[a](b.md)\n` | 1 to 10 (0 to 9 on 0.19.0)    | 1 to 10     |

How the release described it:

- The changelog entry sits under `### Major Changes` (`packages/md/CHANGELOG.md:5`) and its changeset,
  `native-md-byte-order-mark`, is `major` (`docs/migrating-to-1.0.md:1094`). Its text, "every offset
  counts the mark" (`packages/md/CHANGELOG.md:98`), does literally include the tree's offsets, but it
  then names only what eess-md reads at an offset (a task box, a link's text, the place a fix is
  written), not the tree it hands out.
- The migration page, the release's one list of breaks (`RELEASING.md:290`), files it under "Findings
  that can change" (`docs/migrating-to-1.0.md:975`), whose first line is "These are not breaking"
  (`docs/migrating-to-1.0.md:977`), as "offsets count the mark: an escaped `\[x]` is text, not a task box,
  and a link's text is the link's" (`docs/migrating-to-1.0.md:1010`). Nothing names `doc.root`'s
  `position`.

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
its place in the text". The tree's offsets moving is that fix, intended. The release described it as a
fix to what eess-md reads, and the migration page filed it as not breaking, though it changes data a
caller reads.

## Fix

Not designed. The migration page (and the next release's changelog) can name `doc.root`'s
`position.*.offset` in a document opening with the mark, file it with the breaks, and say what a caller
that corrected for it does (remove the correction).

## Verification

- [ ] No red test exists for this defect: the code is right, and a test pinning the offsets (1 to 10 for
      the link above) is green today. The check is of the text: the migration page names `doc.root`'s
      `position` offsets among the breaks (it does not today).
- [ ] `npm run validate` green.

Deferred: 1 — whether a change to data a caller can correct for is a break that a release must mark is a
rule for the release lane, to state in `RELEASING.md`'s "Signalling a breaking change"
(`RELEASING.md:158`); this record does not decide it.
