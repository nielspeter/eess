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

**Breaking (@nielspeter/eess):** a waiver comment that waives nothing is now an error of the rule it names, so **a check that was green can turn red, though you changed nothing.** `// eess-exclude <rule id>: <why>` (in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`, between two JSX tags `{/* eess-exclude … */}`, or a block from `eess-exclude-start` to `eess-exclude-end`) excuses a finding of that rule. Where the rule has no finding there, the comment claims something the code does not bear out, and it excuses the next violation written under it. Up to 1.1.1 (eess-ts 1.2.0) that was told to nobody, or by a line on stderr.

**Upgrade the eess packages together.** `@nielspeter/eess-crossvalidate` 1.x accepts any later eess-ts, eess-md, eess-mermaid and eess-gherkin, so it installs beside the new major of one without a complaint. Your project then holds two kernels, and what a waiver waived in one is not known in the other.

**What to do when a run turns red.** The error names the comment's file and line. First ask whether the comment is still in use:

- **It is not:** the finding was mended, or the comment is no longer on the line above it, or the rule does not judge that file. Delete the comment, or move it back over what it waives. Your run was right about the code, and is green again with no code changed.
- **It is, in a run other than this one.** Do not delete it:
  - _two rules share one id, examine the same file and are checked apart_ (two `.check()` calls, one rule file of two under a command, and in Python each rule of `rules_test()`). Check them together, or give each an id of its own, or write an entry in the `.excluding()` of the rule that has the finding, in place of the comment (with `.expectAllExcluded()` where that is the rule's every finding). Wherever eess sees both, a waiver that one of them uses is in use for the other: `eess-ts check`, `eess check`, their `baseline`, `check --fix`, `checkAll()`, `collectViolations()`, a preset;
  - _two `tsconfig.json`s both take the file in_, with a rule of one id for each that examines it: the same ways out, or let one of them take the file in;
  - _one rule runs under two Python versions_, and finds it under one of them only. Run the rules in one job of the matrix.
- **You closed a document with its waiver:** it moved to a frozen folder, and the rule reads live documents. Delete the comment.
- **An `.excluding()` and a comment excuse one finding:** the exclusion takes it first. Keep one of the two.
- **A Markdown page shows a waiver as an example,** with the id of a rule you have, in a fence inside a quote or an alert, in front matter, or as `// eess-exclude …` in a sentence. Write it in backticks, or with an id no rule holds.

Nothing else removes the error: not `.warn()`, not `.excluding()`, not another waiver, not a baseline, not a diff-aware run. `eess-ts baseline` and `eess baseline` list each such comment with its line.

**What this does not find.** A comment left over that hides a violation already waives something, so nothing is said of it and the run stays green, as before. Read the run's list once, "N findings suppressed by inline … eess-exclude comments": a line there that nobody decided to waive is such a comment.

**Which files are searched:**

- in eess-ts, every file your `tsconfig.json` takes in with `files` and `include`, wherever it lies; not one that only an import brought in, such as a neighbouring package's, and not a dependency's under `node_modules`. Under a `tsconfig.json` whose `files` names an entry alone, no other file is searched;
- in eess-py, every Python file under the project's root that `project()` does not leave out;
- in eess-md, every document of the rule's corpus, frozen ones too, on disk and of texts;
- whether or not the rule selects the file, where eess sees a run: `eess-ts check`, `eess check`, `checkAll()`, `collectViolations()`, a preset, and what `.violations()` hands you. **A rule checked on its own** (`.check()`, `.warn()`, `rules_test()`) speaks of the files where it examined something, so that rules of one id for one package each leave each other's comments alone. A project that only ever checks rules so is not told of a comment in a file no rule examines: make one run over all rules in CI. In any other file a comment is read only where the rule has a finding in that file, as before. So it is in a rule whose builder is your own class extending `TerminalBuilder`, and in a binding of eess-crossvalidate's, which hand eess no files. eess-gherkin and eess-mermaid read no comment in a `.feature` or `.mmd` file, as before.

**A rule that could not judge** (a selector that matches nothing, a condition that threw) says nothing of its waivers, and neither does another rule of its id in the same run. Where eess-ts refuses a project for a file it cannot read, as it does from its version 1.2.0 on, no rule of that run does. Mend that finding first; what is left over is said then.

Beside it:

- The line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` on stderr is gone; the error is said in its place.
- A waiver with no reason that waives nothing is this one error. It was said as "This exclusion states no reason … it is silently suppressing a real finding", which was not true of it. A waiver with no reason over a finding is the error it was.
- eess-md's `adrEnforcement` (Python: `adr_enforcement`) now tells the run what its waiver comments removed: those findings are counted in the run's "N findings suppressed" and in the JSON report's `commentSuppressed`, as every other rule's are.
