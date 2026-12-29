# Bug 1122: an anchor rule whose `ids` answers no list is read as GitHub's, and the links pass

## Status

- **State:** Fixed — 2026-12-28, on `fix-eess-md-anchor-ids-answer`: an anchor rule's `ids` that answers anything but
  a list of texts, and a field's `split` that answers no list, refuse the rule by name (`value-not-data`), in the
  engine, so in both hosts, wherever a link or a field condition reads them. `mentions({ resolve })` does not
  read what `ids` answers and is [bug 1136](./1136-mentions-reads-a-link-under-githubs-ids-whatever-the-callers-anchor-rule-answers.md).
  Before that: Draft. `ids` and `split` were each measured through the released packages
  (`@nielspeter/eess-md` 1.0.6 from npm, Node 24; `eess-md` 1.0.6 from PyPI, Python 3.12) and through stock eess
  8595143, all run, on an invented corpus.
- **Severity:** High — **false green**, in released code. A caller's anchor rule whose `ids` answers `false`, `true`,
  `null`, `undefined`, a text, a number, an object or a `Set` gave a `links(c).should().resolve({ anchorRule })` that
  judged the fragments by GitHub's ids instead, in silence; a fragment that GitHub's rule makes and the caller's does
  not passed. Stock refuses the rule or throws. A field's `split` that answers no list is the same shape: the value was
  read unsplit, and one that satisfies the rule whole passed with a part that does not. The reach is narrow: a
  function typed to answer a list that answers none, in JavaScript or Python, or in TypeScript through a value typed
  `any`.
- **Origin:** self-found · [bug 1112](./1112-a-row-function-that-answers-no-list-passes-every-row.md)'s fix, whose record
  asked that the other places where eess-md reads a caller's answer be read once for the same arm, 2026-12-28
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

## Symptom

One document, `# A`, `## Two Words` and the link `[x](#two-words)`; the rule
`links(c).should().resolve({ anchorRule: { name: 'mine', ids, keepsHtmlAnchor: () => false } })`. An `ids` written as
documented makes other ids than GitHub's (`h0`, `h1`), so the link is a finding.

| `ids` answers                                 | 1.0.6                      | stock 8595143                                              |
| --------------------------------------------- | -------------------------- | ---------------------------------------------------------- |
| a list of other ids                           | 1 finding, examined 1      | the same                                                   |
| `false`, `true`, a number, an object, a `Set` | **no finding, examined 1** | `ArchConfigError`: "gave undefined ids for the 2 headings" |
| `null`, `undefined`                           | **no finding, examined 1** | `TypeError` (`reading 'length'`)                           |
| a text of one letter, `'x'`                   | **no finding, examined 1** | `ArchConfigError`: "gave 1 ids for the 2 headings"         |
| a text of two letters, `'xy'`                 | **no finding, examined 1** | 1 finding: its letters are the two ids                     |
| `[1, 2]`, `['a', null]`                       | 1 finding                  | `TypeError` (`id.toLowerCase is not a function`)           |
| `[1, 2]`, and the link is `[x](#2)`           | **no finding, examined 1** | the same `TypeError`                                       |

The rule's `aliases` answering `false`, `null` or a text is read as no alias: a link to an alias is then a finding,
where stock threw for `false` and made the same finding for the other two. **No pass; left as it is.**

A field's `split`: one document, `**Tags:** a, bad`; the rule
`docs(c).should().haveField({ label: 'Tags', forms: ['bold'], split, oneOf: /^a(, bad)?$/ })`. The value satisfies the
pattern whole; its part `bad` does not.

| `split` answers                                           | 1.0.6                         | stock 8595143                                 |
| --------------------------------------------------------- | ----------------------------- | --------------------------------------------- |
| `['a', 'bad']`                                            | 1 finding (`'bad'`)           | the same                                      |
| `[]`                                                      | "no value this rule can read" | the same                                      |
| `false`, `true`, a text, a number, an object              | **no finding, examined 1**    | `TypeError`: `split.filter is not a function` |
| `null`, `undefined`                                       | **no finding, examined 1**    | `TypeError` (`reading 'filter'`)              |
| a list that holds no text: `[1]`, `[null]`, `['a', null]` | a finding of `'1'`, `'null'`  | the same finding                              |

With a pattern the unsplit value does not satisfy (`/^(a|b)$/`) the same answers are a finding of `'a, bad'` in 1.0.6:
wrong, and not a pass.

Python's `eess-md` 1.0.6 passes the same way: `ids` answering `False`, `True`, `None`, `'x'`, `'xy'` or a dict, and
`split` answering `False`, `True`, `None`, a text or a dict, are each **no finding, examined 1**. A number is refused
there by the host, before the engine reads it.

## Reproduction

```js
import { corpusFromText, docs, links } from '@nielspeter/eess-md'
const c = corpusFromText({ 'a.md': '# A\n\n## Two Words\n\n[x](#two-words)\n' })
const found = links(c)
  .should()
  .resolve({ anchorRule: { name: 'mine', ids: () => false, keepsHtmlAnchor: () => false } })
  .violations()
console.log(found.examined, found.length) // 1 0
const n = corpusFromText({ 'n.md': '# N\n\n**Tags:** a, bad\n' })
const tags = docs(n)
  .should()
  .haveField({ label: 'Tags', forms: ['bold'], split: () => false, oneOf: /^a(, bad)?$/ })
  .violations()
console.log(tags.examined, tags.length) // 1 0
```

## Root cause

Both readers have a stand-in for the time a function has not answered yet, while the rule waits to be read again,
and both read an answer of another kind as "not answered yet", so the stand-in stood for good:

- `Rule::ids` (`native/crates/eess-md-native/src/resolve.rs`) read what is no list as `None` (`text_list`) and gave
  GitHub's ids; a member of the list that was no text was written out as JSON writes it, so a link to `#2` reached the
  id `2`.
- `Field::read` (`native/crates/eess-md-native/src/docs.rs`) had the arm `_ => vec![value.clone()]` for both: the
  value unsplit.

## Fix

By [bug 1112](./1112-a-row-function-that-answers-no-list-passes-every-row.md)'s mechanism, and with its reader: what
the function answered is read as a list of texts or not at all (`host::list_of_texts`, which `haveTableRowsSatisfying`'s
`row` now reads through too), and the reading ends declined (`host::decline`), by `value-not-data`, in the words of
the rule's host. Each reader tells "not answered yet" (the stand-in, as before) from "answered another kind" (the
refusal).

```
eess-native declined rule "…" (value-not-data): `ids` of the mine anchor rule (`anchor_rule`) answered `False` for the 2 headings of a.md. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.
```

```
eess-native declined rule "…" (value-not-data): `split` of the field Tags answered `None` for the value "a, bad" at line 3. It answers a list of texts, the values the one value holds. An answer of another kind is not read as the value unsplit, since its parts would not be judged: correct the function.
```

### What was decided, answer by answer

| the answer                                                  | stock 8595143                                                  | 1.0.6                  | now                     |
| ----------------------------------------------------------- | -------------------------------------------------------------- | ---------------------- | ----------------------- |
| `ids`: a list of texts, one for each heading                | judged by them                                                 | the same               | the same                |
| `ids`: a list of texts of another length                    | `ArchConfigError`                                              | the same               | the same                |
| `ids`: `false`, `true`, a number, an object, a `Set`, `'x'` | `ArchConfigError`                                              | **GitHub's ids**       | refused                 |
| `ids`: `null`, `undefined`                                  | `TypeError`                                                    | **GitHub's ids**       | refused                 |
| `ids`: a text of as many letters as headings                | **its letters, as ids**                                        | **GitHub's ids**       | **refused**, on purpose |
| `ids`: a list that holds a member that is no text           | `TypeError`; judged where every link hits an id that is a text | the member written out | **refused**, on purpose |
| `split`: a list of texts; `[]`                              | the values; no value                                           | the same               | the same                |
| `split`: no list                                            | `TypeError`                                                    | **the value unsplit**  | refused                 |
| `split`: a list that holds a member that is no text         | the member written out                                         | the same               | the same: left          |

Where stock made its own configuration error of an `ids` that is no list ("gave undefined ids"), the refusal now says
what was answered; both fail the run. Two rows differ from stock on purpose and can turn a rule that stock judged
into a refusal; the type is a list of texts, as
[bug 1077](./1077-a-relation-of-another-kind-passes-in-typescript.md) decided for a relation:

- An `ids` that answers a text of exactly as many letters as the document has headings, which stock read as that many
  one-letter ids. In every release since 1.0.0 it was read as GitHub's ids.
- An `ids` whose list holds a member that is no text, such as `['a', null]` from a renderer that gives a heading no id.
  Stock threw where a link's fragment was none of the ids (looking for the nearest one), and was green where every
  link hit an id that is a text; 1.0.6 is green there too. For a heading that has no id the answer is `''`, which
  stock, 1.0.6 and this engine read alike.

A member of `split`'s list that is no text is left as stock and 1.0.6 both read it: the value written out, and judged
as that text. It is a finding where the rule does not take that text, and passes where it does (`['a', null]` under
`/^[a-z]+$/` reads the text `null`); it is left for being stock's answer. No recorded case holds an `ids` or a `split` that answers
another kind, so no recorded answer moves and no `decided.json` is written: this table is the decision.

Python's host refuses a number, and a list that holds one, before the engine is answered
(`author-function-answered-no-data`), as it does for every function.

The places where eess-md reads a caller's answer that
[bug 1112](./1112-a-row-function-that-answers-no-list-passes-every-row.md)'s ledger asked to be read, each where a link,
row or field condition reads it: `row`, `ids` and `split` refuse; `aliases` that answers no list, and
`keepsHtmlAnchor`, read another kind as none and false, which is a finding and no pass, measured; a field's `value`, a
`normalize` and a key take what they are given as a value. That did not close the class. The review of this fix found
two false passes beside it, fixed after it:

- `mentions(c, { pattern, resolve: { anchorRule } })` reads no answer of `ids` at all, an honest one neither:
  [bug 1136](./1136-mentions-reads-a-link-under-githubs-ids-whatever-the-callers-anchor-rule-answers.md).
- `aliases` that answers a list writes out a member that is no text, so `[1]` makes a link to `#1` resolve, where stock
  threw: [bug 1137](./1137-an-anchor-rules-aliases-that-answers-a-list-of-no-texts-is-written-out-and-a-link-passes.md).

That stock kept an
anchor where `keepsHtmlAnchor` answers a truthy value, and 1.0.6 does not, is a false red, recorded and not built here:
[bug 1130](../1130-an-anchor-rules-keeps-html-anchor-that-answers-a-truthy-value-is-read-as-no.md).

## Verification

- [x] Red test written first, through `links(c).should().resolve({ anchorRule })` and `docs(c).should().haveField(…)`
      in each host: `packages/md/tests/an-answer-of-another-kind.test.ts` and
      `packages/md/python/tests/test_md_functions.py`. Red on the engine as it was: 20 of the vitest file's 23 (on the
      released `@nielspeter/eess-binding` 1.1.0) and 13 of the Python file's 63 (on a wheel of this tree with both old
      arms put back), each a row that wants a refusal; the rows that say what stays were green. Green on the fix.
- [x] The engine's own tests (`native/crates/eess-md-native/src/host/tests_answers_of_another_kind.rs`) and the seam's
      (`native/crates/eess-seam/tests/seam/answers_of_another_kind.rs`), in TypeScript's words and in Python's.
- [x] Each refusal broken in place once (the stand-in for good again): of the engine's 6 tests, 3 red for `ids` and 1 for
      `split`; of the seam's 2, both.
- [x] `aliases` measured against stock: no pass where it answers no list, left as it is; a list of no texts is a pass,
      recorded:
      [bug 1137](./1137-an-anchor-rules-aliases-that-answers-a-list-of-no-texts-is-written-out-and-a-link-passes.md).
      `split` measured: the same false pass, mended here.
- [x] The recorded cases of eess-md and the seam do not move, in the engine's replays with stock and in both hosts'; no
      recorded case is declined by the new refusals.

Deferred: none
