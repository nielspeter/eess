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

**Breaking (@nielspeter/eess):** an entry of `.excluding()` that matches no finding of its rule is now an error of that rule, and `silent()` takes a reason. So **a check that was green can turn red, though you changed nothing.** An entry says that a finding is accepted. Where there is none, it excuses the next finding it matches. Up to 1.4.0 (eess-ts 1.5.0, eess-py 1.2.0) that was a line on stderr, `Unused exclusion '…'`, and the run passed.

**How to upgrade: run 2.0 before you write a single reason.**

1. Install 2.0 and run your rules. A type checker (`tsc`, mypy, pyright) reports each `silent('x')` as an error; that stops no rule, and an entry without a reason is judged as any other.
2. Delete each entry that is red everywhere, in every package or project the rule runs over. Look at its rule first, as the first point below says.
3. Take `silent()` off the entries that are never red.
4. Give a reason to what is left.

An entry with a reason is told to nobody again, true or not, so an author who begins with step 4 keeps every dead entry. One adopter with 181 entries, 40 of them in `silent()`, over 1,625 tests: 18 of the 40 were dead and are deleted; 17 were in use in every run and lost `silent()`; 3 were given to every package and are now plain entries of the packages that have the file; 2 have a reason, and so has one entry that was plain. It was 3 files and about 24 places.

**What to do when a run turns red.** The error names the rule, how many subjects it examined, and the entry as you wrote it, and under a command the rule file. First see whether what the entry is for is still in the code, and then whether the entry is in use:

- **It is in the code, and the rule does not look at it any more.** What the rule selects (its `.that()`, or the folders, slices or sides it was given) has stopped to match, after a move, say, and it examines fewer subjects than you expect. Mend the selection and **keep the entry**: it is what showed you. In the project above six right entries were red for this, over a rule that looked at 4 methods of 49.
- **It is not in use:** its finding was mended, or what it was for is renamed or gone, as a rule that ends in `.notExist()` asks. Take it out of the list. Your run was right about the code, and is green again with no code changed.
- **You kept it to say that something is not there,** not yet or no longer. Take it out, and say that on the rule, of what it forbids or, in eess-ts, of a layer: `.expectMissing('src/legacy/**')`, in Python `.expect_missing("app/legacy/**")`. Both are in the last releases of 1.x, so you can write them before you upgrade. The rule forbids what it did, and fails the day the folder is there. An entry in `silent()` would stay quiet that day.
- **It never matched.** A text is compared whole with a finding's element, its file and its message, and a file is an absolute path, so `'src/legacy.ts'` matches nothing. Write the end of the path as a pattern: `/\/src\/legacy\.ts$/`, in Python `pattern(r"/src/legacy\.py$")`.
- **It is in use, but not by this rule or not in this run.** Do not delete it there:
  - _one list is given to rules of different ids:_ give each rule the entries it uses;
  - _two rules share one id and are checked apart_ (two `.check()` calls, one rule in a loop over packages, one rule file of two under a command, and in Python each rule of `rules_test()`): check them together, or give each an id of its own. Wherever eess sees both, an entry that one of them uses is in use for the other: `eess-ts check`, `eess check`, their `baseline`, `check --fix`, `checkAll()`, `collectViolations()`, a preset;
  - _one rule runs over several projects, or under two Python versions,_ and only some have the finding: declare the entry, with the reason: `silent('worker.ts', 'only the api workspace has a worker')`.

**What the upgrade does not find:** an entry left over that already excuses a violation. It matches something, so it is in use, and the run stays green as before. Nothing lists what `.excluding()` took, so read your lists once: an entry whose reason nobody knows may be one.

Nothing else removes the error: not `.warn()`, not another exclusion, not a waiver comment, not a baseline, not a diff-aware run. `eess-ts baseline` and `eess baseline` list each such entry with what to do, also where they leave the file as it was. A rule that could not judge says nothing of its list. Where eess-ts refuses a project for a file it cannot read, as it does from 1.2.0 on, no rule of that run does. Mend that first; what is left over is said then.

**`silent(pattern, reason)`.** The reason is required. `silent('x')` no longer type-checks, in TypeScript or in Python; it still runs, declares nothing, and the entry is judged like any other. An entry in `silent()` that matches nothing in any of your projects is told to nobody, so read those when you read the list.

Beside it:

- An entry that matches a finding another entry of the list takes first is in use. It was called unused.
- An exclusion of a finding that nothing may suppress is no longer called stale.
- eess-md reads `silent()`, which it refused. On Node, `silent` is now exported by each package whose rules take `.excluding()`; `@nielspeter/eess-md`, `@nielspeter/eess-gherkin` and the entries of `@nielspeter/eess-crossvalidate` that export `correspondence` did not.
- `.expectAllExcluded()` is as it was. With this, a rule that declares it and passes has an exact list: every finding is excused, and every entry excuses one.
