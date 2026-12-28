# Bug 1122: an anchor rule whose `ids` answers no list is read as GitHub's, and the links pass

## Status

- **State:** Draft. Measured through the released package (`@nielspeter/eess-md` 1.0.6 from npm, Node 24) and through
  stock eess 8595143, both run, on an invented corpus. No red test written.
- **Severity:** High as measured — **false green**, in released code. A caller's anchor rule whose `ids` answers
  `false`, `null`, `undefined` or a text gives a `links(c).should().resolve({ anchorRule })` that judges the fragments
  by GitHub's ids instead, in silence; a fragment that GitHub's rule makes and the caller's does not passes. Stock
  refuses the rule or throws. The reach is narrow: an `ids` typed `(headings) => readonly string[]` that answers no
  list, in JavaScript or through a value typed `any`; in Python it is not measured.
- **Origin:** self-found · [bug 1112](./fixed/1112-a-row-function-that-answers-no-list-passes-every-row.md)'s fix, whose record
  asked that the other places where eess-md reads a caller's answer be read once for the same arm, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

One document, `# A`, `## Two Words` and the link `[x](#two-words)`; the rule
`links(c).should().resolve({ anchorRule: { name: 'mine', ids, keepsHtmlAnchor: () => false } })`.

| `ids` answers            | 1.0.6                      | stock 8595143                                              |
| ------------------------ | -------------------------- | ---------------------------------------------------------- |
| other ids, one a heading | 1 finding, examined 1      | the same                                                   |
| `false`                  | **no finding, examined 1** | `ArchConfigError`: "gave undefined ids for the 2 headings" |
| `null`, `undefined`      | **no finding, examined 1** | `TypeError` (`reading 'length'`)                           |
| a text, `'x'`            | **no finding, examined 1** | `ArchConfigError`: "gave 1 ids for the 2 headings"         |

The rule's `aliases` answering `false`, `null` or a text is read as no alias: the link to an alias is then a finding,
where stock threw for `false` and made the same finding for the other two. No pass.

Read and not measured: a field's `split` that answers no list is read as the value unsplit
(`native/crates/eess-md-native/src/docs.rs`, the arm `_ => vec![value.clone()]`), where stock throws
(`split.filter is not a function`); and a member of a list that is no text is written out as JSON's text in each of
these three places.

## Reproduction

```js
import { corpusFromText, links } from '@nielspeter/eess-md'
const c = corpusFromText({ 'a.md': '# A\n\n## Two Words\n\n[x](#two-words)\n' })
const found = links(c)
  .should()
  .resolve({ anchorRule: { name: 'mine', ids: () => false, keepsHtmlAnchor: () => false } })
  .violations()
console.log(found.examined, found.length) // 1 0
```

## Root cause

`text_list` (`native/crates/eess-md-native/src/resolve.rs`) answers `None` for what is no list, and `Rule::ids` reads
`None` as "not answered yet", which it stands in for with GitHub's ids while the rule waits to be read again. An
answer of another kind is thus the stand-in for good.

## Fix

Not built; the direction is [bug 1112](./fixed/1112-a-row-function-that-answers-no-list-passes-every-row.md)'s: an answer
that is no list of texts refuses the rule by name (`value-not-data`), with what the function answered and what it
answers. `split` is decided with it, against what stock did.

## Verification

- [ ] Red test written first, through `links(c).should().resolve({ anchorRule })` in each host: an `ids` that answers `false` does not pass.
- [ ] `aliases` and a field's `split` are measured against stock and decided.

Deferred: none
