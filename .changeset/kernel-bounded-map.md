---
'@nielspeter/eess-binding': none
---

Internal: the engine's kernel owns the bounded map a link or a handle keeps between requests (a
read, a keep, a replace and the trim), and eess-md's kept parses and eess-ts's held files keep
through it, so the invariant the trim's skipped walk relies on holds by its type (bug 0718). Nothing
a caller sees changes.
