---
'@nielspeter/eess': patch
'@nielspeter/eess-binding': patch
---

eess's exported formatters (`formatViolations`, `formatViolationsPlain`, `formatViolationsJson`,
`formatViolationsGitHub`) cost less than half of what they cost on 1.0.1 (over 100 findings,
`formatViolationsJson` from about 510 µs to about 120 µs, bug 0710): the engine reads the findings once,
straight from the request, writes the JSON report as it makes it, and hands the report back beside its
answer line rather than escaped into it. Every report is the same.
