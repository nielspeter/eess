---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
'eess-py': patch
---

The summary of `check` counts as failing only a rule that has a finding left, in every dialect's command line. With `--baseline` (and with `--changed`), a rule whose every finding was held back was still counted: three rules, two of them with an accepted finding each and one new finding of the third, read `3 of 3 rules failing · 1 violation`. It now reads `1 of 3 rules failing · 1 violation`. The findings shown and the exit code were right and do not change; a run with no baseline and no `--changed` says what it said.
