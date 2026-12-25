---
'@nielspeter/eess': patch
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-md': patch
'eess-py': none
---

A run lists two configuration findings that a reader can tell apart as two (bugs 0782 and 0621). `eess-ts check` and
`checkAll` list a misconfiguration that several rules report once, and took two for one by their file, their rule and their
subject alone: two failures of one code-block parser for two reasons, or two links on one line that eess-md cannot read, were
one finding, and it said that it was reported twice. Their line, their message and their `Fix:` are compared too. A run that
failed on such a finding may list more of them than before; no run that passed fails for it, and one that lists the same
finding from many rules lists it once, as it did. The same holds of `eess-mermaid check` and of `dedupeConfigFindings`, which a
script gate calls itself.
