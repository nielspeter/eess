---
'@nielspeter/eess-binding': patch
---

A baseline for rules written in Python (plan 1063), in the engine. The `eess` run reads the baseline file
its `filters` name and says on its summary line how many findings it held back, and a run `eess-baseline`
writes one. Such a file says `"identity": "file-and-count"`: a finding is known by its rule, its file and its
text, as many times as the file holds it, because eess-py names an element by its text (`# type: ignore`) and
the rule and the text alone would be one identity for every such comment of a project. What a baseline says
of itself names the command of the host that wrote the rules.

For eess-ts one thing is new: `withBaseline()` of a file that `eess baseline` wrote throws, naming the file and
what to write, where it would have read it as its own and matched nothing or by accident. eess-ts's own
baseline files, their identity and every sentence it says are what they were.
