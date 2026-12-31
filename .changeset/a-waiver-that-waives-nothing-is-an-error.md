---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': major
'@nielspeter/eess-ts': major
'@nielspeter/eess-md': major
'@nielspeter/eess-mermaid': major
'@nielspeter/eess-gherkin': major
'@nielspeter/eess-crossvalidate': major
'eess-py': major
---

**Breaking (@nielspeter/eess):** a waiver comment that waives nothing is now an error of the rule it names, so **a check that was green can turn red, though you changed nothing.** `// eess-exclude <rule id>: <why>` (in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`, between two JSX tags `{/* eess-exclude … */}`, or a block from `eess-exclude-start` to `eess-exclude-end`) excuses a finding of that rule. Where the rule has no finding there, the comment excuses the next violation written under it. In 1.x that was told to nobody, or by a line on stderr.

**Upgrade the eess packages together, and delete the comment, unless another run needs it.** [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go and shows what a run says. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#inline-exclusion-comments) has each way it comes about with its way out, when a comment is in use and only this run does not know it, and which files are searched.

Beside it:

- The line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` on stderr is gone; the error is said in its place.
- A waiver with no reason that waives nothing is this one error. It was said as "This exclusion states no reason … it is silently suppressing a real finding", which was not true of it. A waiver with no reason over a finding is the error it was.
- eess-md's `adrEnforcement` (Python: `adr_enforcement`) now tells the run what its waiver comments removed: those findings are counted in the run's "N findings suppressed" and in the JSON report's `commentSuppressed`, as every other rule's are.
