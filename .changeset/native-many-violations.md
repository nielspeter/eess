---
'@nielspeter/eess': major
'@nielspeter/eess-ts': major
---

A rule with more violations than one function call takes arguments is reported, not a crash (bug 0667's audit). On Node 24 a call can take about 120,000 arguments, fewer the deeper it is made, and the host appended a rule's violations with a spread (`push(...violations)`), one argument each: `check()`, `violations()`, `checkAll()`, `collectViolations()` and `eess-ts check` over a rule that found more threw `RangeError: Maximum call stack size exceeded`. They are appended one at a time now, and so are the rules a rule file exports in `eess-ts doctor`, the declarations of one exported name, and the rules `strictBoundaries()` makes per boundary folder found on disk.
