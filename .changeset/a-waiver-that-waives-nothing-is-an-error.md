---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
'@nielspeter/eess-md': minor
'@nielspeter/eess-gherkin': minor
'@nielspeter/eess-crossvalidate': minor
'eess-py': minor
---

**A check that was green can turn red, though you changed nothing.** A waiver comment that waives nothing is now an error of the rule it names. `// eess-exclude <rule id>: <why>` (in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`, or a block from `eess-exclude-start` to `eess-exclude-end`) excuses a finding of that rule. Where the finding is gone and the comment was left, the comment claimed something the code no longer bore out, and it excused the next violation written under it: a pass resting on a reason written for something else.

**Who is affected, first:** a project with a waiver comment left over a line where its rule finds nothing. The finding names the ways it comes about, for eess cannot tell them apart: the finding it was written for was fixed; the comment is no longer on the line above it; the rule does not judge this file; or an `.excluding()` of the rule takes the finding first.

**What to do:** delete the comment (or, if it is one line away from what it is to waive, move it). The finding names its file and line. Nothing else removes it: not `.warn()`, not `.excluding()`, not another waiver, not a baseline, not a diff-aware run.

**Who is affected, second: two rules of one id, checked apart. Such a run was right, with no comment left over, and it is red after the upgrade.** A rule checked on its own (`.check()`, `.warn()`, `.violations()`, one rule file of two under a command, and in Python each rule of `rules_test()`) is taken as the only one of its id, and says that the other's waiver waives nothing. Do not delete that comment: check the rules that share the id together, or give each an id of its own; the finding says so. Wherever eess sees both, a waiver that one of them uses is in use for the other: `eess-ts check`, `eess check`, their `baseline`, `check --fix`, `checkAll()`, `collectViolations()`, a preset.

**Not affected:** a package that imports a neighbouring package's sources, with one shared rule id in both. A waiver in the neighbour's file is the neighbour's: a rule reads the waivers of the files under its own project's folder (in eess-ts the nearest folder, at or above the `tsconfig.json`'s, that holds a `package.json`; in eess-py the project's root), and of another file only where it has a finding in it, as before.

A rule that could not judge (a selector that matches nothing, a condition that threw) says nothing of its waivers, and neither does another rule of its id in the same run: mend that finding first, and what is left over is said then.

What changes, by dialect:

- **Every dialect that reads waiver comments:** where a rule has a finding in the same file as such a comment, the line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` on stderr is gone and the error is said in its place, at `.check()`, `.warn()`, `.violations()` and the command lines. A run that passed beside that line (its other findings waived, or held back by a baseline) now fails.
- **eess-py, eess-ts and eess-md:** the same comment in a file where the rule has no finding at all, which nothing read until now, is the same error. In eess-md that is every document of the rule's corpus, frozen ones too, on disk and of texts. In eess-py and eess-ts it is every file under the project's own folder, but for a dependency's sources under `node_modules`. Whether or not the rule selects the file makes no difference in any of the three. A builder of your own that extends `TerminalBuilder` is not covered: it hands eess its findings and no files.
- **eess-crossvalidate:** in a file with no finding of the rule the comment is still read by nothing, for a binding holds two dialects' files and hands eess neither's.
- **eess-gherkin and eess-mermaid:** no comment in a `.feature` or `.mmd` file is read as a waiver, as before.
- **eess-md's `adrEnforcement`** (Python: `adr_enforcement`) now tells the run what its waiver comments removed: those findings are counted in the run's "N findings suppressed" and in the JSON report's `commentSuppressed`, as every other rule's are.
- A waiver with no reason that waives nothing is this one error. It was said as "This exclusion states no reason … it is silently suppressing a real finding", which was not true of it. A waiver with no reason over a finding is the error it was.

For a comment that was left over this is a fix by RELEASING.md's rule ("A fix that makes a wrongly green run red is not a break"): a run that rested on such a comment rested on a claim that was false.
