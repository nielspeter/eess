---
'@nielspeter/eess-crossvalidate': major
---

**Breaking (@nielspeter/eess-crossvalidate):** presets and correspondences are judged by eess's
native engine, which `@nielspeter/eess` loads from `@nielspeter/eess-binding`, over the projects,
corpora, diagrams and feature sets the dialects load. Verdicts, findings and reports are the same
as before; `picomatch` is no longer a dependency.

- On a platform the release ships no library for, every preset fails with
  `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
  platforms the release ships.
- How often, and in what order, a function of yours that a preset calls (a selection's `identify`,
  a predicate) is called is not promised. A pure function sees no difference.
