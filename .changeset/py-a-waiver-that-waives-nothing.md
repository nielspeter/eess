---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'eess-py': minor
---

eess-py: a waiver comment that waives nothing is said. A `# eess-exclude <rule id>: <why>` (or a block, `# eess-exclude-start` to `# eess-exclude-end`) that names a rule and waives no finding of it is a warning of that rule, at the comment's file and line, in every Python file of the rule's project and not only where the rule has a finding. Until now such a comment in a file with no finding of its rule was told to nobody, and waived the next violation written under it.

It is a warning, and no build that passed fails: `eess check` lists it in every format, counts it (`0 failing · 1 warning`) and exits as before; `.check()` and `.warn()` say it as an `ArchWarning` and raise nothing, so under pytest it is in the warnings summary of a passing test; `.violations()` writes nothing and hands back the same list as before, with the comments in a new attribute of the receipt, `stale_waivers`. Nothing removes it but removing the comment (or a violation it waives again): not a waiver, not `.excluding()`, not a baseline. From the next major release of eess-binding it is an error.

What you may see that you did not before: one more warning in a report or in pytest's summary, and a `warning` annotation under `--format github`. A run that fails on any output on stderr, on any annotation or on any Python warning (`-W error`) is changed by it. Where a rule has a finding in the same file, the line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` is no longer written for a Python project. `eess check`, `.check()` and `.warn()` say the warning in its place. `.violations()` does not: in 1.0.0 it wrote that line as an `ArchWarning`, and now it writes nothing of such a comment, so a caller that reports for itself reads `receipt.stale_waivers`.

The warning names three ways a waiver comes to waive nothing, for eess cannot tell them apart: the finding it was written for is gone, the comment is no longer on the line above it, or the rule does not judge this file. Until the major release a left-over waiver still waives a violation that lands under it; the warning is what tells you to remove it first.

`eess` for Python: `Receipt.stale_waivers`. Nothing an npm consumer of `@nielspeter/eess`, eess-ts, eess-md or the other dialects can observe changes in this release: their rules are told of such a comment where they were before, in the same words.
