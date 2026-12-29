# Bug 1136: `mentions({ resolve: { anchorRule } })` reads each link under GitHub's ids, whatever the caller's `ids` answers

## Status

- **State:** Draft, reproduced on the released packages (`@nielspeter/eess-md` 1.0.6 from npm, Node 24; `eess-md` 1.0.6
  from PyPI, Python 3.12) and compared with stock eess 8595143, all run, on an invented corpus. No red test yet, not
  fixed.
- **Severity:** High. A **false green**, in released code, and not only for an answer of another kind: an `ids` written
  as documented is asked for and never used. A predicate or a condition of the author's over a mention's
  `link.target.fragment` is judged by GitHub's ids, in silence. The reach is a rule over `mentions()` that gives
  `resolve` an anchor rule of its own and reads the fragment; what reads the mention's document or path only
  (`beLinked`, `areLinked`) is not touched.
- **Origin:** self-found · the review of [bug 1122](./fixed/1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s
  fix, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

One document, `# A`, `## Two Words` and the mention `[plan 1](#two-words)`. The caller's anchor rule makes other ids
than GitHub's (`h0`, `h1`), so the link points at no heading. `links(c).should().resolve({ anchorRule })` says so;
`mentions(c, { pattern, resolve: { anchorRule } })` hands the author's function a target whose fragment is `found`.

| `ids` answers                 | `links().resolve()`, 1.0.6 | a condition over the target, 1.0.6 | a predicate over the target (`notExist`), 1.0.6 | both over the target, stock 8595143                |
| ----------------------------- | -------------------------- | ---------------------------------- | ----------------------------------------------- | -------------------------------------------------- |
| `['h0', 'h1']`, as documented | 1 finding                  | **no finding, examined 1**         | **no finding, examined 0**                      | 1 finding                                          |
| `['h0']`, one id too few      | `ArchConfigError`          | **no finding, examined 1**         | **no finding, examined 0**                      | `ArchConfigError`: "gave 1 ids for the 2 headings" |
| `false`                       | no finding                 | **no finding, examined 1**         | **no finding, examined 0**                      | `ArchConfigError`: "gave undefined ids"            |
| `null`                        | no finding                 | **no finding, examined 1**         | **no finding, examined 0**                      | `TypeError` (`reading 'length'`)                   |

The two "no finding" of `links().resolve()` are [bug 1122](./fixed/1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s,
refused since its fix; that fix does not reach `mentions()`. In Python the predicate answers the same for the first
three rows.

## Reproduction

```js
import { corpusFromText, links, mentions } from '@nielspeter/eess-md'
const c = corpusFromText({ 'a.md': '# A\n\n## Two Words\n\nSee [plan 1](#two-words).\n' })
const ids = (headings) => headings.map((_, at) => `h${at}`)
const anchorRule = { name: 'mine', ids, keepsHtmlAnchor: () => false }
const missed = {
  description: 'link to no anchor',
  test: (m) => m.link.target.fragment.kind !== 'found',
}
const resolve = { anchorRule }
console.log(links(c).should().resolve(resolve).violations().length) // 1
const rule = mentions(c, { pattern: /plan \d/g, resolve })
  .that()
  .satisfy(missed)
  .should()
  .notExist()
console.log(rule.violations().length) // 0; stock: 1
```

```python
from eess import define_predicate
from eess_md import corpus_from_text, links, mentions, pattern

c = corpus_from_text({"a.md": "# A\n\n## Two Words\n\nSee [plan 1](#two-words).\n"})
ids = lambda headings: [f"h{at}" for at, _ in enumerate(headings)]
anchor_rule = {"name": "mine", "ids": ids, "keeps_html_anchor": lambda element, attribute: False}
missed = define_predicate("link to no anchor", lambda m: m.link.target.fragment.kind != "found")
print(len(links(c).should().resolve(anchor_rule=anchor_rule).violations()))  # 1
rule = mentions(c, pattern=pattern(r"plan \d"), resolve={"anchor_rule": anchor_rule}).that().satisfy(missed)
print(len(rule.should().not_exist().violations()))  # 0
```

## Root cause

Read from the code, not yet proven by a changed build. The mentions as the author's functions read them, each with its
link's target, are made once for a judgement and kept (`add_views` in
`native/crates/eess-md-native/src/mentions_rule.rs`, through `kept` in `native/crates/eess-md-native/src/host.rs`). They are made in the first reading of the
rule, when `ids` has not been answered: `Rule::ids` gives GitHub's ids meanwhile and notes what it asks for. The next
reading has the answer, and is served what the first one made. So nothing reads the answer: not its ids, not that it
holds too few, not that it is no list.

`kept` says it holds "what a reading made that the next reading makes the same", and nothing holds a caller to it.

## Fix

Not built here. The fault is in `kept`: it may hold what was made while a function's answer was still wanted.

## Verification

- [ ] A red test first, through `mentions(c, { pattern, resolve: { anchorRule } })` in each host: `ids` as documented,
      `ids` with one id too few, and `ids` of another kind; a predicate and a condition over the target.
- [ ] Every use of `kept` read, with whether it can hold what was made while an answer was wanted.
- [ ] The recorded cases of eess-md and the seam do not move.

Deferred: none
