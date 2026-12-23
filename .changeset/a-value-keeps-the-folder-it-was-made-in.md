---
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-gherkin': patch
'@nielspeter/eess-mermaid': patch
'@nielspeter/eess-md': patch
'@nielspeter/eess-crossvalidate': patch
---

A rule judged after the process changed folder now answers for the folder its project, feature set or
diagram was made in, and a binding for the folder each of its inputs was made in (bug 0971). eess-md's
own rules are not fixed: see below. Before, a value made from a relative path
(`project('tsconfig.json')`, `workspace([…])`, `features({ roots })` with no `cwd` or a relative one,
`diagram('d.mmd')`) was read again at each `.check()` from the folder the process stood in by then. Where
that folder held clean files of the same paths, the rule passed over them, and nothing said which folder
was read.

**A check that passed can fail, though you changed nothing.** Who is affected: a process that makes a
value in one folder and judges a rule over it after `process.chdir()`: a test that runs after another
test changed folder, a runner that visits several packages in one process, a script that enters a folder
before it checks. Such a rule is now judged over the files the value was made from. Where those files are
gone, it fails or is refused. A process that never changes folder sees no difference.

What changes, per package:

- **eess-ts**: `project()` and `workspace()` keep the tsconfig paths as they resolved when called. A
  finding's `file` was absolute and is; the terminal shows it from where the process stands
  (`../a/src/x.ts`). `project(<absolute path>)` after `project('tsconfig.json')` of the same file is now
  right too.
- **eess-gherkin**: `features()` keeps its folder. With no `cwd`, a finding's `file` is absolute, as
  before. With a relative `cwd`, it is written under that `cwd` as before while the process stands in the
  folder the set was made in, and from another folder it leads back to the file from there
  (`../a/g/x.feature`), where `g/x.feature` would name another file.
- **eess-mermaid**: `diagram(<path>)` keeps its folder; a finding's `file` is the path as given in the
  folder it was made in, and leads back to it from another (`../a/d.mmd`). A diagram given as its own text
  is as before.
- **eess-crossvalidate**: every binding judges each input in the folder that input was made in, a
  `corpus()` too: a binding read a corpus made with no `cwd`, or a relative one, from the folder the
  process stood in.
- **eess-md**: `corpus()` now records its folder for the bindings above. **eess-md's own rules are not
  fixed after a change of folder.** They judge the documents of the folder the corpus was made in, but a
  corpus made with a relative `cwd` (`cwd: 'docs'`) then reads two things from the folder the process stands
  in: a waiver comment in that folder's `docs/x.md` waives the finding, and a pointer (`src/a.ts:9`) is
  checked against that folder's file. Either can make a rule pass that should fail. Its finding's `file`
  (`docs/x.md`) names that folder's document too. A corpus made with no `cwd`, or an absolute one, is right.
  Until it is fixed: give `corpus()` an absolute `cwd` if your process changes folder.
- **The command lines** `eess-ts` and `eess-mermaid` stand in the folder the run began in for every rule
  file and every rule. Every rule file, given as an argument or in the config's `rules`, is looked for from
  there, and a relative `project('tsconfig.json')` or `diagram('d.mmd')` in it is the one there. Before, a
  rule file that called `process.chdir` as it loaded moved both for the rule files after it:
  `eess-ts check mover.rules.ts plain.rules.ts` could judge another folder's rule file, or this folder's
  rule file over another folder's project, and exit 0.

  **What changes for a rule file that moves the process on purpose:** its move lasts through its load, not
  through its rules. If a rule file calls `process.chdir()` as it loads (often
  `process.chdir(import.meta.dirname)`) and a predicate, a condition or a lazily made value of its own reads
  a relative path while the rule is judged (`./allowlist.json`), that read was from the folder the file
  moved to and is now from the folder the command was run in. It reads another file, or throws where none is
  there. What to do: name such a file by an absolute path (`path.join(import.meta.dirname, …)`), or read it
  as the rule file loads.

  **A limit:** the working directory is one for the whole process. A rule file that leaves a timer which
  moves the process later (`setTimeout(() => process.chdir(…))`) can still move a later rule file that
  awaits at top level before it names its project, and such a run can pass over the wrong folder. Not fixed.

- **eess** (the kernel): the plan a rule is judged by is written with these paths from where the process
  stands. No public API changes.

**What to do now:** upgrade and run your checks. If one fails that passed, read its findings: they are in
the folder the value was made in, which the rule never judged after the change of folder.
