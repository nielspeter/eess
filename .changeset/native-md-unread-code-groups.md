---
'@nielspeter/eess-md': major
---

Under `mentions(corpus, { pattern, keepBackticks: true })`, a mention eess-md cannot read is shown to a predicate with its `codeGroups` unknown, as its `inCode`, `link` and `span` already are (bug 0679). A predicate that reads `codeGroups` on such a mention cannot judge it, so the rule reports the mention as unread, whichever way the predicate selects. It read `undefined` there: a predicate requiring a group in code decided the mention out, and the rule examined nothing and passed. Without `keepBackticks` no mention has `codeGroups`, and nothing changes.
