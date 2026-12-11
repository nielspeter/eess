# Bug 0669: a byte order mark puts every source slice one character early

## Status

- **State:** Fixed — 2026-12-09, in the native release: in a document that opens with a byte order mark,
  every offset counts the mark, so what eess-md slices with an offset is the node it names (a link's text, an
  escaped `\[x]`, the place a fix is written); a column on line 1 still does not count it (eess-md-native's
  `links.rs`; the native-engine work's findings 0003 and 6096). Reproduced 2026-11-28 on main (8595143c,
  Node 24.22.0) through `corpusFromText`.
- **Severity:** Medium — a runtime false red that nothing clears: an escaped `\[x]` after the mark is
  read as a box and reported `md/malformed-box`, which `.excluding()` and `marks` cannot suppress; and
  every link autofix in a document that starts with the mark disappears. No false green was found.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

The same document, with and without a leading U+FEFF. Line numbers do not move: every violation and
every link reports the same `line` both ways (no eess-md link or violation carries a column). What
moves is everything eess-md reads by slicing the source at the parser's offsets. Measured with
`corpusFromText({ 'docs/a.md': text, 'docs/moved/target.md': '# T\n' }, { roots: ['docs/a.md'] })`,
where `text` is this document, with and without `\uFEFF` in front:

```markdown
[one](./target.md) on line 1

# Title

[two](./target.md) and [ghost](./ghost.md)

[ref]: ./target.md

[three][ref]

<a href="./gone.html">html</a>

- \[x] escaped, not a box
- [ ] a real box
```

| Measured                                                                            | Without BOM                      | With BOM                               |
| ----------------------------------------------------------------------------------- | -------------------------------- | -------------------------------------- |
| `links().should().resolve()` findings, by line                                      | L1, L5, L5, L7, L11              | L1, L5, L5, L7, L11                    |
| …of them carrying a `fix` (moved link, reference definition)                        | 3 (spans over `"./target.md"`)   | 0                                      |
| `MdLink.urlStart` / `urlEnd` of `[one](./target.md)` on line 1                      | 6 / 17                           | absent                                 |
| `MdLink.block.text` of that link                                                    | `"[one](./target.md) on line 1"` | `"\uFEFF[one](./target.md) on line 1"` |
| `collectTaskItems` on line 13, `- \[x] escaped, not a box`                          | not a box                        | `[x]`, state `malformed`               |
| `taskItems(c).that().areOpen().should().notExist()`, on the Reproduction's document | 0 findings                       | 1: `L5 md/malformed-box`               |

## Reproduction

Against a build of main (`npm ci && npm run build -w @nielspeter/eess && npm run build -w @nielspeter/eess-md`),
from any directory, with `MD` the absolute path of `packages/md/dist/index.js`:

```js
const { corpusFromText, links, taskItems } = await import(MD)
const body = '# Plan\n\n[one](./target.md)\n\n- \\[x] escaped, not a box\n- [x] done box\n'
for (const bom of ['', '\uFEFF']) {
  const c = corpusFromText({ 'a.md': bom + body, 'moved/target.md': '# T\n' }, { roots: ['a.md'] })
  const fixes = links(c)
    .should()
    .resolve()
    .violations()
    .map((v) => v.fix)
  const boxes = taskItems(c).that().areOpen().should().notExist().violations()
  console.log(
    JSON.stringify(bom),
    fixes,
    boxes.map((v) => `L${v.line} ${v.ruleId}`),
  )
}
```

Without the mark: one fix (`./target.md` → `./moved/target.md`) and no task-item finding. With it:
`[ undefined ]` and `[ 'L5 md/malformed-box' ]`. The same holds for `corpus()` over a file on disk:
`readFileSync(…, 'utf8')` keeps the mark.

## Root cause

micromark steps over a leading U+FEFF without counting it, so every `position.offset` in the tree is
measured from the character after it. Checked directly with `mdast-util-from-markdown` on
`'\uFEFF[a](b.md)\n'`: the link is at offsets 0–9, and slicing the text there gives `"\uFEFF[a](b.md"`.
eess-md keeps the mark in `doc.text` (`packages/md/src/corpus.ts` line 92 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/corpus_load.rs`) reads it; `parseMarkdown`,
`packages/md/src/model/prose.ts` line 148 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/prose.rs`), parses it as is) and slices that text at the tree's offsets, so
each slice starts one character early:

- link URL spans: `packages/md/src/model/links.ts` line 372 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/links.rs`). The guard at line 374 then fails, so the span,
  and with it the autofix, is dropped. That guard is why no wrong span was emitted.
- reference definitions: `packages/md/src/model/definitions.ts` line 58 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-md-native/src/links.rs`), the same way.
- task items: `packages/md/src/model/task-items.ts` line 160 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/tasks.rs`) reads the written mark from the slice, and
  line 170 tests the character before the paragraph for the `\` that escapes a box, so an escaped box
  is read as a box.
- line 1 by column: `packages/md/src/model/links.ts` lines 193 and 315 at 8595143 slice the line at the parser's
  column, which on line 1 is counted after the mark.

`packages/md/src/model/html-attributes.ts`, `fix-check.ts`, `phrasing.ts` and `mentions.ts` slice by
offset too and were not measured. The only BOM handling in eess-md is front-matter detection
(`packages/md/src/model/prose.ts` lines 113 and 128 at 8595143, tested with a BOM since
[bug 0087](./0087-frontmatter-parsed-as-setext-heading.md)); it does not touch offsets.

## Fix

Not designed. Candidates: one owner that maps a tree offset (and a line-1 column) to a text offset,
adding one when the text opens with U+FEFF, used by every slicing site; or the mark stripped where
the text enters the corpus, with fix spans shifted back, since a fix is applied to the file as it is
on disk. Either way a fix's span must land on the file's bytes, mark included.

## Verification

- [x] Red first: the reproduction above as a test through `corpusFromText`. Today the BOM document
      has no link fix and one `md/malformed-box`; both must match the document without the mark.
      _Done:_ the Reproduction on the native release's tree (2026-12-09): one fix and no task-item finding
      with the mark and without; `links::tests::a_byte_order_mark_keeps_its_place_in_every_offset` and
      `tasks::tests::an_escaped_box_after_a_byte_order_mark_is_no_box` in eess-md-native.
- [x] A fix emitted for a BOM document, applied to the file on disk, rewrites exactly the URL. _Done:_ the
      fix's span is 15 to 26 with the mark and 14 to 25 without, the URL in the text as read from disk.
- [x] Each slicing site listed under Root cause is covered by a BOM case, or named as unaffected. _Done-otherwise:_
      one owner of the offsets: the hand-off tree counts the mark, so every slicing site reads offsets
      that name its place in the text (finding 0003).
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none
