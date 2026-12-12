---
'@nielspeter/eess-md': major
---

**Breaking:** `corpus()` and `corpusFromText()` freeze no document unless you name its folder in `frozen` (bug 0497, ADR-022 clause 1). Built without `frozen`, a corpus froze every document under `**/completed/**` or `**/archived/**`, two folder names of one working method; a caller whose history lives elsewhere got nothing frozen, and one whose `completed/` is not history got it frozen anyway.

What changes for a corpus built without `frozen` over such a folder: its documents are live, so `pointers().areLive()` and every rule over live documents examine their code pointers (a stale pointer there is now a finding), `links().haveLiveTargets()` keeps a link into one, `beLinkedBack()` asks one to link back, and `areFrozen()` selects none. To keep the old reading, name the folders: `frozen: ['**/completed/**', '**/archived/**']`. A named glob is judged, as before (bug 0499): one that marks none of the corpus's documents is refused unless it is named in `expectEmptyFrozen`, so name only the folders your corpus holds.
