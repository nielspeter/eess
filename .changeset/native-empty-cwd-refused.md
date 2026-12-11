---
'@nielspeter/eess-md': major
'@nielspeter/eess-crossvalidate': major
---

A corpus or a file set whose `cwd` is an empty text is refused by name: `corpus({ cwd: '' })` (eess-md),
and `files({ cwd: '' })` and the corpus eess-crossvalidate loads, now throw `… cwd is an empty text, which
names no folder: give the folder, or leave it out for the working directory`. An empty text names no
folder; before, the walk read nothing there and the rules over it judged nothing, or refused a root that
matched no file (finding 5993). A folder whose name is not UTF-8 is now read by its bytes, where it was
passed over without a word.
