---
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-gherkin': patch
'@nielspeter/eess-mermaid': patch
'@nielspeter/eess-md': patch
'@nielspeter/eess-crossvalidate': patch
---

A rule judged after the process changed folder now answers for the folder its project, feature set,
diagram or corpus was made in (bug 0971). Before, a value made from a relative path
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
- **eess-md**: its own rules judged the right folder and are unchanged; `corpus()` now records its folder
  for the bindings above. Not fixed: a corpus made with a relative `cwd` still reports `docs/x.md`, which
  after a change of folder names the file of the folder the process stands in, though the finding is the
  other one's. `adrCitationsResolve` does the same with no `cwd`.
- **The command lines** `eess-ts` and `eess-mermaid`: every rule file, given as an argument or in the
  config's `rules`, is looked for from the folder the run began in. A rule file that calls `process.chdir`
  as it loads moved where the next one was looked for, and with a file of the same name there, that file's
  rules were judged and the run exited 0.
- **eess** (the kernel): the plan a rule is judged by is written with these paths from where the process
  stands. No public API changes.

**What to do now:** upgrade and run your checks. If one fails that passed, read its findings: they are in
the folder the value was made in, which the rule never judged after the change of folder.
