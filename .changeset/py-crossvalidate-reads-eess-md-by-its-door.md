---
'@nielspeter/eess-md': none
'@nielspeter/eess-crossvalidate': none
'eess-py': none
---

eess-md's Python package has `eess_md.internal`, what a dialect that binds eess-md is built on, and eess-crossvalidate's Python package imports through it instead of eess-md's private modules (bug 1033). Nothing changes in either npm package, and neither Python package is published yet.
