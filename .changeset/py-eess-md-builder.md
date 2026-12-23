---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-md's rules can be written in Python (plan 0686, task 82, part b1): `eess_md` (`packages/md/python`), a typed builder
generated from eess-md's description on the kernel's Python half, whose plans are those TypeScript's builder writes, each
recorded one compared. It judges none yet and says so by name (`not-judged-yet`). The steps every rule has (`because()`,
`rule()`, `excluding()`, the declarations) are generated once, for `eess.Rule`, and eess-py's rules take them from there: its
API is the same. Nothing is published.
