---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

eess-ts's `generateBaseline` now says which findings it could not put in the baseline (bug 0638): a
configuration finding, which reports that a rule could not judge, for example because its selector
matched nothing. Up to 1.0.5 it left such a finding out and said nothing, so a script that writes its
baseline this way looked fine over a rule that enforces nothing.

- It prints each one to stderr, with its `Fix:` line.
- It returns them as `refused`, a new optional member of the delta, there only where something was
  refused.

The file it writes is the same, and **the call still returns, so the script still exits 0**. The rule is
not lost: the next `eess-ts check --baseline` over it fails and names it, as it did before.

**Who is affected:** a script that calls eess-ts's `generateBaseline`, usually with
`collectViolations`. `eess-ts baseline` already listed these findings and exited 1, and is unchanged.

**What to do now:** where such a line is printed, fix what it names (the selector, or `.expectEmpty()`
where matching nothing is meant). To stop the script on it, test the delta:
`if (generateBaseline(violations, path).refused) process.exitCode = 1`.
