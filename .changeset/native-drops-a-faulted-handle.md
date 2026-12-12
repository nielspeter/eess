---
'@nielspeter/eess': major
---

A rule the native engine faulted on no longer fails every rule after it in the same process. A
fault (a panic in the engine) is still reported on the rule it happened in, as
`eess-native faulted on rule "…" (panic): …`, a failure against the engine; the handle that faulted
is then dropped, and the next rule is judged on a new one, which loads its project or corpus again
(finding 6085). Before, every later rule of the process, and every later test of a test file,
failed with `(earlier-panic)` in place of its own verdict.
