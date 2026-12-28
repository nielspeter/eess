---
'@nielspeter/eess-binding': patch
---

eess-py parses each text once (bug 0896).
Whether a module binds a name on every way through it was read from a parse of the module's whole text, one for each
name asked of it. The module's own statements, as that reading reads them, are now kept with the text's facts. No
answer changes; the first rule of a run that asks about imports takes less time on a large project.
