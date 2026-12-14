---
'@nielspeter/eess-md': patch
---

`findState` from `@nielspeter/eess-md/rules/ledger` works when that subpath is the only thing a caller
imports (bug 0711); it threw "called before eess-md's seam loaded" unless the package root had been
imported first.
