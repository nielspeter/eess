---
'@nielspeter/eess-binding': minor
'eess-py': none
---

eess-binding's eess-py engine reads a new operation, `derived`: whether what eess-py's host derived a
project's roots or an interpreter's environment from still holds, judged from the stamps the host took
by the kernel's rule for a read (bugs 0797 and 0832). eess-py needs a binding that reads it, and pins
the binding's version exactly. eess-py's roots, runs and interpreter environment are then held to the
disk as the engine's own read is, each by its own paths (bug 0831), and derived again where one changed.
