# Bug 1137: an anchor rule's `aliases` that answers a list of no texts is written out, and a link to it passes

## Status

- **State:** Draft, measured on the released package (`@nielspeter/eess-md` 1.0.6 from npm, Node 24) and on stock eess
  8595143, both run, on an invented corpus. No red test yet, not fixed.
- **Severity:** High. A **false green**, in released code, and a narrow one: a member of the list that is no text is
  written out, so only a link whose fragment is that text (`#1`, `#null`) passes by it. Stock threw.
- **Origin:** self-found · the review of [bug 1122](./fixed/1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s
  fix, whose Draft named `aliases` and whose closed record had left this out, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

One document, `# A` and `## Two Words`, with a link; the rule
`links(c).should().resolve({ anchorRule: { name: 'mine', ids, aliases, keepsHtmlAnchor: () => false } })`, whose `ids`
answers `h0`, `h1`.

| `aliases` answers | the link     | 1.0.6                      | stock 8595143                                  |
| ----------------- | ------------ | -------------------------- | ---------------------------------------------- |
| `['1']`           | `[x](#1)`    | no finding                 | no finding: the alias is that text             |
| `[1]`             | `[x](#1)`    | **no finding, examined 1** | `TypeError`: `alias.indexOf is not a function` |
| `[null]`          | `[x](#null)` | **no finding, examined 1** | `TypeError` (`reading 'indexOf'`)              |

It is the shape of the row `[1, 2]` of `ids` in
[bug 1122](./fixed/1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md), which is refused since its fix.
An `aliases` that answers no list at all is read as no alias, which is a finding and no pass, as that record measured.

## Reproduction

```js
import { corpusFromText, links } from '@nielspeter/eess-md'
const c = corpusFromText({ 'a.md': '# A\n\n## Two Words\n\n[x](#1)\n' })
const ids = (headings) => headings.map((_, at) => `h${at}`)
const anchorRule = { name: 'mine', ids, aliases: () => [1], keepsHtmlAnchor: () => false }
console.log(links(c).should().resolve({ anchorRule }).violations().length) // 0; stock throws a TypeError
```

## Root cause

`Rule::aliases` (`native/crates/eess-md-native/src/resolve.rs`) reads the answer with `text_list`, which writes a member
that is no text as JSON writes it.

## Fix

Not built. `aliases` read as `ids` is, by `list_of_texts`, and the rule refused by `value-not-data`. What is then to be
said of an `aliases` that answers no list, which reads as no alias today, belongs to the same change.

## Verification

- [ ] A red test first, through `links(c).should().resolve({ anchorRule })` in each host.
- [ ] A list that holds a member that is no text refuses the rule; a list of texts, and an empty one, read as before.

Deferred: none
