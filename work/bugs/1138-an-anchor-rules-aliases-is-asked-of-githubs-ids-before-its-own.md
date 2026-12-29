# Bug 1138: an anchor rule's `aliases` is asked of GitHub's ids before its own, and a function right for its own ids ends the rule

## Status

- **State:** Draft, reproduced on the released package (`@nielspeter/eess-md` 1.0.6 from npm, Node 24) and compared with
  stock eess 8595143, both run, on an invented corpus. No red test yet, not fixed.
- **Severity:** Medium. A false red: where the author's `aliases` throws for an id their rule never makes, the rule ends
  in that error, though every link is right. No verdict is wrong otherwise, as what `aliases` answered for the other
  ids is not read. Nothing passes by it.
- **Origin:** self-found · measuring what `aliases` is handed for
  [bug 1137](./fixed/1137-an-anchor-rules-aliases-that-answers-a-list-of-no-texts-is-written-out-and-a-link-passes.md),
  2026-12-29
- **Reported:** 2026-12-29

## Symptom

One document, `# A`, `## Two Words` and the link `[x](#h1)`, under an anchor rule whose `ids` answers `h0`, `h1`.

| `aliases`                                                  | 1.0.6                                      | stock 8595143       |
| ---------------------------------------------------------- | ------------------------------------------ | ------------------- |
| `(id) => []`, noting each `id`                             | asked of `a`, `two-words`, `h0`, `h1`      | asked of `h0`, `h1` |
| `(id) => table[id].slice()`, a table that holds `h0`, `h1` | `TypeError`, thrown for `a`; the rule ends | no finding          |

## Reproduction

```js
import { corpusFromText, links } from '@nielspeter/eess-md'
const c = corpusFromText({ 'a.md': '# A\n\n## Two Words\n\n[x](#h1)\n' })
const table = { h0: ['top'], h1: ['second'] }
const ids = (headings) => headings.map((_, at) => `h${at}`)
const aliases = (id) => table[id].slice()
const anchorRule = { name: 'mine', ids, aliases, keepsHtmlAnchor: () => false }
console.log(links(c).should().resolve({ anchorRule }).violations().length) // throws; stock: 0
```

## Root cause

`anchors_of` (`native/crates/eess-md-native/src/resolve.rs`) asks `aliases` of each id that `Rule::ids` gives, and while
`ids` has not been answered those are GitHub's, the stand-in. The engine's own law is that a value read after an answer
not given yet is not handed on (`Apart` in `native/crates/eess-md-native/src/host.rs`); this reader does not hold to it.

## Fix

Not built. `anchors_of` asks nothing of ids that stand in for the author's: it makes the set again in the next reading.

## Verification

- [ ] A red test first, through `links(c).should().resolve({ anchorRule })` in each host: `aliases` is asked of the ids
      the rule makes, and of no other.
- [ ] The recorded cases of eess-md and the seam do not move.

Deferred: none
