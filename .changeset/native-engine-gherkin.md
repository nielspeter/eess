---
'@nielspeter/eess-gherkin': major
---

**Breaking (@nielspeter/eess-gherkin):** feature files are loaded and judged by eess's native engine,
which `@nielspeter/eess` loads from `@nielspeter/eess-binding`. Verdicts, findings and
reports are the same as before; `picomatch` is no longer a dependency.

- On a platform the release ships no library for, every rule fails with
  `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
  platforms the release ships.
- How often, and in what order, a `satisfy()` function is called is not promised: it is asked step
  by step. A pure function sees no difference.
