---
'@nielspeter/eess-binding': none
---

Internal: eess-md's engine keeps the parses of the texts it read in a type that only reads and keeps
them, so the invariant its trim relies on holds by construction (bug 0701). Nothing a caller sees
changes.
