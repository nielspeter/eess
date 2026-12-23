---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-md's rules can be written in Python (plan 0686, task 82, part b1): `eess_md` (`packages/md/python`), a typed builder
generated from eess-md's description on the kernel's Python half, whose plans are those TypeScript's builder writes, each
recorded one compared. It judges none yet and says so by name (`not-judged-yet`). The steps every rule has (`because()`,
`rule()`, `excluding()`, the declarations) are generated once, for `eess.Rule`, and eess-py's rules take them from there, with
the same plans. Two things are other in eess-py: `excluding()` takes `silent()` too, a waiver that is not noted where it waives
nothing (`eess_py.silent`, `eess_py.SilentExclusion`); and a wrong argument of one of these steps (`because(5)`,
`rule(id=5)`, `excluding(["a"])`) is a `TypeError` on its own line, where it was refused when the rule was judged. Nothing is
published.
