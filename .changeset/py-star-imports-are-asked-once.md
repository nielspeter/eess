---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

**The first rule of a run is faster where files import with `*`.** For each name that a file took by a `*` import, eess-py asked again which modules that import may take. It asks once for each file now. On a large Django application the first rule of a run takes 2.7 s of processor time instead of 5.5 s. Where few files import with `*`, the time stays about as it was. No verdict changes.
