---
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

`links(…).select()` asks the engine for its links as tables, each document, block and section path
written once (bug 0709): over 9,640 links the answer is 2.3 MB where it was 7.1 MB, and a select takes
about 50 ms where it took about 190 (eess-md 0.19.0: about 130 for a first select). Every selected link
is as before.
