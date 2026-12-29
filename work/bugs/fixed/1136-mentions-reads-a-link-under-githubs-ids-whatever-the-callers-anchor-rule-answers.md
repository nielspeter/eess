# Bug 1136: `mentions({ resolve: { anchorRule } })` reads each link under GitHub's ids, whatever the caller's `ids` answers

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-md-kept-before-answered`: what a judgement makes while a function's answer
  is still wanted, or while it notes a refusal, is not kept, so a mention's target is made of what the caller's `ids`
  answered; and no function of the author's is handed a target made of the stand-in. In the engine, so in both hosts.
  Before that: Draft, reproduced on the released packages (`@nielspeter/eess-md` 1.0.6 from npm, Node 24; `eess-md` 1.0.6
  from PyPI, Python 3.12) and compared with stock eess 8595143, all run, on an invented corpus.
- **Severity:** High. A **false green**, in released code, and not only for an answer of another kind: an `ids` written
  as documented is asked for and never used. A predicate or a condition of the author's over a mention's
  `link.target.fragment` is judged by GitHub's ids, in silence. The reach is a rule over `mentions()` that gives
  `resolve` an anchor rule of its own and reads the fragment; what reads the mention's document or path only
  (`beLinked`, `areLinked`) is not touched.
- **Origin:** self-found · the review of [bug 1122](./1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s
  fix, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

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

The two "no finding" of `links().resolve()` are [bug 1122](./1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s,
refused since its fix; that fix does not reach `mentions()`. In Python the predicate answers the same for the
first three rows. A `select()` by such a predicate selects nothing in 1.0.6, too.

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

Proven by the changed build. The mentions as the author's functions read them, each with its link's target, are made once
for a judgement and kept (`add_views` in `native/crates/eess-md-native/src/mentions_rule.rs`, through `kept` in
`native/crates/eess-md-native/src/host.rs`). They were made in the first reading of the rule, when `ids` had not been
answered: `Rule::ids` gives GitHub's ids meanwhile and notes what it asks for. The next reading had the answer, and was
served what the first one made. So nothing read the answer: not its ids, not that it held too few, not that it was no
list.

`kept` said it holds "what a reading made that the next reading makes the same", and nothing held a caller to it.

## Fix

In `kept`, so no caller has to know: a judgement counts how often its readings met an answer the host has not given, or
noted what they must end in, and what was made while that count moved is not kept. The next reading makes it again.

- **An answer that was wanted.** What was made is made of a stand-in.
- **A refusal that was noted.** The next reading starts with none, so a value served from before would lose it. No rule
  reaches this today, since the reading ends there (below); the door is closed for the next caller of `kept`.
- **What the reading asks beside it** changes nothing: only what is asked while the value is made counts.
- **What gives a stand-in without asking** does not count. Three readers do so where the reading waits already (a cause's
  member the host writes, `agreeWithFolder`'s `normalize`, a vocabulary's); no kept value is made through one of them, and
  `kept`'s comment says so.

And in `bind_views` (`native/crates/eess-md-native/src/mentions_rule.rs`), for a rule and for `select()`: where the targets
are made of the stand-in, or the anchor rule's answer ends the rule, the reading stops before any function of the
author's is handed one, as a selection that waits already does (`collect` in
`native/crates/eess-md-native/src/corpus_rule.rs`). With the first half alone the verdict is right, and the author's
function is still called once with a target that no rule of theirs made, on which it may throw.

**The cost** stays what `kept` was built for, as a count of makings: a rule read three times (for `ids`, then for a
predicate inside `not()`) makes its mentions' views twice, of the stand-in and of the answer. A rule whose `resolve` names
no function makes them once, whatever else it waits for, as before.

### What outlives a reading of a rule, each read

| what                                                                         | can it hold what was made of a stand-in?                 |
| ---------------------------------------------------------------------------- | -------------------------------------------------------- |
| `kept`, the views of the mentions that are read (its one caller)             | **yes**, by a run: this bug                              |
| `kept`, the views of the mentions that are not read (the same caller)        | no: they hold no target, and ask nothing                 |
| the host's answers, by argument and by element                               | no: they are what the host answered                      |
| a hand-written condition's findings, by its request                          | no: a condition is not called while a reading waits      |
| the anchor sets a held corpus keeps                                          | no: a caller's rule is turned away (`anchor_set`)        |
| the refusal of a caller's anchor rule                                        | no: noted of an answer, never of a stand-in              |
| the vocabularies a rule names                                                | no: read again in each reading                           |
| what a rule's reader prepares (a fix's functions, an agreement's last value) | no: the rule is read from its plan again in each reading |
| a corpus's trees, scans, boxes and files                                     | no: made of the documents, and ask nothing               |

Every other row than the first is by reading. A `mentions()` rule that reads no target (`beLinked` alone) does not ask
`ids`, as before: an `ids` that breaks its contract is then not refused, where stock refuses it; no verdict turns on it.

No recorded case gives `mentions()` an anchor rule of the caller's, so no recorded answer moves and no `decided.json` is
written: each row of the Symptom's table is stock's answer now, or
[bug 1122](./1122-an-anchor-rule-whose-ids-answers-no-list-is-read-as-githubs.md)'s refusal where stock threw.

## Verification

- [x] A red test first, through `mentions(c, { pattern, resolve: { anchorRule } })` in each host, for a predicate and a
      condition over the target, and `select()`: `packages/md/tests/mentions-under-an-anchor-rule.test.ts`, 15 of 17 red on
      the released engine, and `packages/md/python/tests/test_md_functions.py`, 6 of its 7 new rows red on the released
      wheels. The rows that were green say what stays.
- [x] The engine's tests (`native/crates/eess-md-native/src/host/tests_kept.rs`), 4 of 5 red before the fix, the fifth
      being the cost's guard; the count of makings was written with the fix. The seam's
      (`native/crates/eess-seam/tests/seam/mentions_resolve.rs`), both red.
- [x] Each deciding branch broken in place once, the engine's tests red each time: `kept` keeping what waited (4), what
      noted a refusal (1), or nothing at all (4); a target handed on while waiting (2), after a refused answer (1), after a
      broken contract (1).
- [x] What outlives a reading was read, above.
- [x] The recorded cases of eess-md and the seam do not move, in the engine's replays with stock and in both hosts'.
- [x] `aliases` is asked of the stand-in's ids by the same first reading: a false red, recorded, not built here:
      [bug 1141](../1141-an-anchor-rules-aliases-is-asked-of-githubs-ids-before-its-own.md).

Deferred: none
