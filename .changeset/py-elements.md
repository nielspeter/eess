---
'eess-py': none
'@nielspeter/eess-binding': none
---

What the engine hands a function that a rule's author writes in Python is described once, in `native/api/eess-py.json`
(`elements`), and the frozen records of `eess_py` are generated from it; `npm run check:api` fails where the description
and what the engine sends differ (plan 0686, task 108). No rule takes such a function yet, so nothing an adopter installs
changes.
