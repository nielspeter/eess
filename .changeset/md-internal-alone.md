---
'@nielspeter/eess-md': patch
---

`tagIsLanguage`, `proseText` and `unclosedFences` from `@nielspeter/eess-md/internal` work when that
subpath is the only thing a caller imports (bug 0715); they threw "called before eess-md's seam loaded"
unless the package root had been imported first, as `rules/ledger`'s `findState` did before 1.0.2.
