---
'eess-py': none
---

eess-py's rules can be written in Python (plan 0686, tasks 75 and 81): a builder generated from
eess-py's description (`native/api/eess-py.json`, ADR-027 clause 2), typed, whose plans are those
the engine reads, and a runtime that makes a rule's request with the environment and the roots.
`.check()` and `eess check` follow. Nothing is published.
