# Bug 1137: an anchor rule's `aliases` that answers a list of no texts is written out, and a link to it passes

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-md-kept-before-answered`: an `aliases` that answers anything but a list of
  texts, `null` or nothing refuses the rule by name (`value-not-data`), in the engine, so in both hosts. Before that:
  Draft, measured on the released package (`@nielspeter/eess-md` 1.0.6 from npm, Node 24) and on stock eess 8595143, both
  run, on an invented corpus.
- **Severity:** High. A **false green**, in released code, and a narrow one: a member of the list that is no text is
  written out, so only a link whose fragment is that text (`#1`, `#null`) passes by it. Stock threw.
- **Origin:** self-found · the review of [bug 1122](./1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s
  fix, whose Draft named `aliases` and whose closed record had left this out, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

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
[bug 1122](./1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md), which is refused since its fix.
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

By [bug 1122](./1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s mechanism: the answer is read by
`list_of_texts`, and the reading ends declined where it is none.

```
eess-native declined rule "…" (value-not-data): `aliases` of the mine anchor rule (`anchorRule`) answered a list that holds the number 1 for the id "h0". It answers a list of texts, the other fragments the id answers to, and an empty list for none. An answer of another kind is not read as no alias, nor a member of it as the text it is written out as, since the links would be judged by aliases their author did not write: correct the function.
```

What was decided, answer by answer; each cell of the first two columns was run, for a link to an id, to the alias and to
neither:

| `aliases` answers                          | stock 8595143                                                                | 1.0.6                                | now                     |
| ------------------------------------------ | ---------------------------------------------------------------------------- | ------------------------------------ | ----------------------- |
| a list of texts; `[]`                      | the aliases; none                                                            | the same                             | the same                |
| `null`, `undefined`                        | no alias (`?? []`)                                                           | the same                             | the same                |
| `false`, `true`, a number, an object       | `TypeError`                                                                  | no alias                             | refused                 |
| a list that holds a member that is no text | `TypeError` where a link hits no id and no alias that is a text; else judged | **the member written out**           | **refused**, on purpose |
| a text                                     | **its letters, as aliases**                                                  | no alias                             | **refused**, on purpose |
| a `Set` of texts                           | **its members, as aliases**                                                  | no alias: a link to one is a finding | **refused**, on purpose |

Three rows can turn a rule that stock judged into a refusal; the type is a list of texts, as for `ids`. No recorded case
holds an `aliases` that answers another kind, so no recorded answer moves and no `decided.json` is written: this table is
the decision. Python's host refuses a number, and a list that holds one, before the engine reads it.

## Verification

- [x] A red test first, through `links(c).should().resolve({ anchorRule })` in each host, on the released engine:
      `packages/md/tests/an-answer-of-another-kind.test.ts`, 4 of its 8 new rows red, and
      `packages/md/python/tests/test_md_functions.py`, 5 of 6. The engine's
      (`native/crates/eess-md-native/src/host/tests_answers_of_another_kind.rs`), 1 of 2, and the seam's
      (`native/crates/eess-seam/tests/seam/answers_of_another_kind.rs`), 1 of 1. The rows that were green say what stays.
- [x] A list that holds a member that is no text refuses the rule; a list of texts, an empty one, `null` and nothing read
      as before, held by a test that is red where `null` is refused.
- [x] The recorded cases of eess-md and the seam do not move, in the engine's replays with stock and in both hosts'.

Deferred: none
