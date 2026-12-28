---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

`eess baseline` counts entries in the `(+, −)` it prints, as the numbers around its arrow do. Before, it counted each text of a file once, however many entries held it. So a new finding of a text the file already held was written into the baseline as `Baseline updated: 1 → 2 entries (+0, −0)`, with no word that the file now accepts it, and two of a file's three findings mended read `4 → 2 entries (+0, −0)`. They now read `(+1, −0). The +1 are findings this file now accepts that it did not before.` and `(+0, −2)`. Read the `+` before you commit a baseline written again: if you committed one after 1.0.0 printed `+0` beside an arrow that went up, it took in that many findings. `eess check --baseline` was right throughout and failed on the new finding. `eess-ts baseline` does not change.
