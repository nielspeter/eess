# Bug 1130: an anchor rule's `keepsHtmlAnchor` that answers a truthy value is read as "no", and the link is a finding

## Status

- **State:** Draft, reproduced on the released packages (`@nielspeter/eess-md` 1.0.6 from npm, Node 24; `eess-md` 1.0.6
  from PyPI, Python 3.12) and compared with stock eess 8595143, all run, on an invented corpus.
- **Severity:** Medium. A false red: the answer is read as `false`, so a link to an anchor the author's rule keeps is a
  finding. It fails closed, and nothing passes by it. The reach is a function in JavaScript or Python that answers
  something other than true or false; TypeScript's types refuse it.
- **Origin:** self-found · the fix of [bug 1122](./fixed/1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md),
  measuring that this function lets nothing pass, 2026-12-28
- **Reported:** 2026-12-29

## Symptom

One document, `# A`, `<a id="kept"></a>` and the link `[x](#kept)`; the rule
`links(c).should().resolve({ anchorRule: { name: 'mine', ids, keepsHtmlAnchor } })`.

| `keepsHtmlAnchor` answers    | 1.0.6, Node   | 1.0.6, Python                                           | stock 8595143               |
| ---------------------------- | ------------- | ------------------------------------------------------- | --------------------------- |
| `true`                       | no finding    | no finding                                              | no finding                  |
| `false`, `null`, `undefined` | 1 finding     | 1 finding                                               | 1 finding                   |
| `1`                          | **1 finding** | refused by the host: `author-function-answered-no-data` | no finding: truthy, so kept |
| a text, an object, `[]`      | **1 finding** | **1 finding** (an empty list is falsy in Python)        | no finding: truthy, so kept |

The function a JavaScript author is most likely to write so is one that answers what `match()` gave, which is a list.
The finding says that "the mine anchor rule does not count" the element "as an anchor", which is not what the function
said.

## Reproduction

```js
import { corpusFromText, links } from '@nielspeter/eess-md'
const c = corpusFromText({ 'a.md': '# A\n\n<a id="kept"></a>\n\n[x](#kept)\n' })
const keepsHtmlAnchor = (element, attribute) => attribute.match(/^id$/)
const found = links(c)
  .should()
  .resolve({
    anchorRule: { name: 'mine', ids: (hs) => hs.map((_, i) => `h${i}`), keepsHtmlAnchor },
  })
  .violations()
console.log(found.length) // 1; stock: 0
```

## Root cause

`Rule::keeps` (`native/crates/eess-md-native/src/resolve.rs`) compares what the function answered with `true`; any
other answer is "no".

## Fix

Not built. The same question is open for eess-crossvalidate's functions over Gherkin and TypeScript in
[bug 1041](./1041-gherkin-ts-reads-an-answer-of-another-kind-as-none.md); the two are decided alike. Two directions: read
the answer as the host's language reads a condition, as stock did, or refuse it by `value-not-data`, as
[bug 1122](./fixed/1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md) does for `ids`. A refusal can turn
red a rule that is green today: the function is asked of elements that no link names too.

## Verification

- [ ] A red test first, through `links(c).should().resolve({ anchorRule })` in each host.
- [ ] An answer that is neither true nor false is read by the decided direction, in the words of the rule's host.

Deferred: none
