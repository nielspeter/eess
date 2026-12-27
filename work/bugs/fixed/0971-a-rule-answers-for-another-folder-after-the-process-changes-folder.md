# Bug 0971: a rule answers for another folder after the process changes folder

## Status

- **State:** Fixed — 2026-12-23, on `eess-ts-bug-0971`: a project, a workspace, a feature set and a diagram keep
  the folder they were made in, and a binding judges each input in its own. Not a corpus made with a relative
  `cwd`, in what is read for it at judging ([bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md)), and
  not past a timer one rule file left ([bug 0991](../0991-a-timer-of-one-rule-file-moves-a-later-one-that-awaits.md)).
- **Severity:** High — **false green**: a rule made over a folder that holds the drift passes, because it is
  judged over the files of the folder the process stands in when `.check()` runs.
- **Origin:** a review, which reported it for eess-gherkin. Measured here for each dialect: eess-ts, eess-mermaid
  and eess-crossvalidate do the same; eess-md does not in the rows below. It does in two others, found after
  the fix: [bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md).
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

A value made from a relative path (`features({ roots })`, `features({ roots, cwd: 'g' })`,
`project('tsconfig.json')`, `diagram('d.mmd')`) does not keep the folder it was made in. Each `.check()` reads
the path again from the working directory of that moment. Folder `a` holds the drift, folder `b` holds clean
files of the same paths, folder `c` is empty. The value and its rule are made in `a`:

| made in `a`                                                     | judged in `a` | after `process.chdir('../b')` | after `process.chdir('../c')`                         |
| --------------------------------------------------------------- | ------------- | ----------------------------- | ----------------------------------------------------- |
| eess-gherkin `features({ roots })`                              | fails, right  | **passes**                    | fails: "loaded zero units"                            |
| eess-gherkin `features({ roots, cwd: 'g' })`                    | fails, right  | **passes**                    | refuses: `ENOENT … scandir 'g'`                       |
| eess-gherkin `features({ roots, cwd: <absolute> })`             | fails, right  | fails, right                  | fails, right                                          |
| eess-ts `project('tsconfig.json')`                              | fails, right  | **passes**                    | refuses: `c/tsconfig.json: No such file or directory` |
| eess-ts `project(<absolute>)`                                   | fails, right  | fails, right                  | fails, right                                          |
| eess-mermaid `diagram('d.mmd')`                                 | fails, right  | **passes**                    | refuses: "the diagram does not parse: lexer:1:2 …"    |
| eess-md `corpus({ roots })`, and with `cwd: 'docs'`             | fails, right  | fails, right                  | fails, right                                          |
| eess-crossvalidate `diagramMatchesCode(diagram, project)`       | fails, right  | **passes**                    | refuses: "eess-mermaid parse failed"                  |
| eess-crossvalidate `scenarioCitationsResolve(corpus, features)` | fails, right  | **passes**                    | fails: "a source that loaded zero units"              |

Every row is the same on `main`'s build and on the published packages (eess-gherkin 1.0.0, eess-ts 1.0.5,
eess-md 1.0.4, eess-mermaid 1.0.1, eess-crossvalidate 1.0.5, with eess-binding 1.0.4). Judged in `b` alone,
without a first `.check()` in `a`, the rows read the same: nothing is kept from an earlier judging.

Per dialect:

| dialect            | `main` (2608c442)            | published                    |
| ------------------ | ---------------------------- | ---------------------------- |
| eess-gherkin       | answers for the other folder | answers for the other folder |
| eess-ts            | answers for the other folder | answers for the other folder |
| eess-mermaid       | answers for the other folder | answers for the other folder |
| eess-crossvalidate | answers for the other folder | answers for the other folder |
| eess-md            | right                        | right                        |

Where the other folder holds no such file the run is refused or fails, so the pass needs a file of the same
path there. eess-mermaid's refusal there names the wrong cause: a path that names no file is read as a diagram's
own text, and `d.mmd` does not parse.

Two more things measured:

- the set itself is not what the rule judges. After the change of folder `set.scenarios()` still gives `a`'s two
  scenarios while the rule over that set passes;
- `project()` keeps what it made by its absolute path (`packages/ts/src/core/project.ts:78`), and the kept value
  holds the argument of the first call. So `project('tsconfig.json')` after `project(<absolute>)` of the same
  file in one process is right, and `project(<absolute>)` after `project('tsconfig.json')` is not.

## Reproduction

The reporter's script, for eess-gherkin. It prints `a fails: 2 findings` and `b passes`, twice:

```js
// node gherkin-chdir.mjs   (where @nielspeter/eess-gherkin is installed)
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { features, scenarios } from '@nielspeter/eess-gherkin'
const top = mkdtempSync(join(tmpdir(), 'gherkin-chdir-'))
const one = '  Scenario: one\n    Given x\n'
for (const [folder, text] of [
  ['a', one + one],
  ['b', one],
]) {
  mkdirSync(join(top, folder, 'g'), { recursive: true })
  writeFileSync(join(top, folder, 'g/x.feature'), `Feature: F\n${text}`)
}
for (const options of [{ roots: ['**/*.feature'] }, { roots: ['*.feature'], cwd: 'g' }]) {
  process.chdir(join(top, 'a'))
  const rule = scenarios(features(options)).should().haveUniqueTitles()
  for (const folder of ['a', 'b']) {
    process.chdir(join(top, folder))
    try {
      rule.check()
      console.log(JSON.stringify(options), folder, 'passes')
    } catch (e) {
      console.log(JSON.stringify(options), folder, 'fails:', e.violations?.length, 'findings')
    }
  }
}
```

The other rows have the same shape, each case in a process of its own (see `project()` above):

| row                        | in `a`                                                  | in `b`                        | rule                                                                            |
| -------------------------- | ------------------------------------------------------- | ----------------------------- | ------------------------------------------------------------------------------- |
| eess-ts                    | `src/x.ts` calls `eval`                                 | `src/x.ts` does not           | `functions(project('tsconfig.json')).should().notContain(call('eval'))`         |
| eess-mermaid               | `d.mmd`: `Foo` with `<<kernel>>`, and `Extra` without   | `d.mmd`: `Foo` alone          | `classes(diagram('d.mmd')).should().haveStereotype('kernel')`                   |
| eess-md                    | `docs/x.md` links to `./gone.md`                        | `docs/x.md` links to `./y.md` | `links(corpus({ roots: ['docs/**'] })).that().areInternal().should().resolve()` |
| `diagramMatchesCode`       | the diagram's `Extra` is no class of `src/x.ts`         | the diagram holds `Foo` alone | `diagramMatchesCode(d, p)`, `d` and `p` made in `a`                             |
| `scenarioCitationsResolve` | `stories/s.md` cites `'two'`, `g/x.feature` holds `one` | `g/x.feature` holds `two`     | `scenarioCitationsResolve(c, s)`, `c` and `s` made in `a`                       |

## Root cause

A rule is judged from its plan
([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)): the engine makes
the value again from the call that made it. The host records that call with its arguments as written, and sends
`process.cwd()` anew with every request (`packages/core/src/native-seam.ts:571`). The engine reads a relative
path from that folder:

- eess-gherkin: `features(options)` is recorded with the caller's options (`packages/gherkin/src/native.ts:123`),
  and the root goes along only where `cwd` was given, as given (`packages/gherkin/src/native.ts:98`). At judging,
  `load_call` reads the roots from the run's folder (`native/crates/eess-gherkin-native/src/plan.rs:54`, called
  at `native/crates/eess-gherkin-native/src/plan.rs:212`).
- eess-ts: `project(tsConfigPath)` is recorded with the path as passed (`packages/ts/src/core/project.ts:74`),
  one line above the line that makes it absolute for its own cache. The engine joins it to the run's folder
  (`native/crates/eess-ts-native/src/loading.rs:61`). `workspace([…])` is recorded the same way
  (`packages/ts/src/core/project.ts:294`, `native/crates/eess-ts-native/src/loading.rs:58`); not run here.
- eess-mermaid: `diagram(input)` is recorded with its input (`packages/mermaid/src/native.ts:253`) and loaded
  again in the run's folder (`native/crates/eess-mermaid-native/src/plan.rs:190`).
- eess-crossvalidate takes the values of those three and judges them by their recorded calls, in the run's folder
  (`native/crates/eess-seam/src/crossvalidate.rs:66`).
- eess-md judges the right documents because a corpus is read once, when `corpus()` is called, and the engine
  holds what it read (`packages/md/src/corpus.ts:116`). **That is not all it reads** (a correction, after the
  fix): with a relative `cwd`, a finding's waiver and a pointer's target are read by path at judging, from where
  the process stands, and a rule passes over another folder's files:
  [bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md). The rows of eess-md in the tables above are right for what they
  ran, a link's resolution, and no more.

## Why it matters

A rule file's value is often made once, at the top of a module, and judged later: in a test that runs after
another test changed folder, in a runner that visits several packages in one process, in a script that enters a
folder before it checks. Each of those can judge the files of another folder under the name of the first and
pass, and nothing in the output says which folder was read: the findings and the summary carry relative paths.
How often adopters change folder between the two was not measured.

## Fix

**A value keeps the folder it was made in.** The engine is as it was: it makes a value again from its recorded
call, in the folder each request names, the one the process stands in. What changed is what the host records
and writes, so that the call leads to the same files from any folder. No Rust changed, and no recorded answer.

- **The kernel, for eess-gherkin, eess-mermaid, eess-md and eess-crossvalidate.** A recorded call that reads a
  relative path keeps the folder it was made in beside its arguments (`MadeIn`,
  `packages/core/src/native-seam.ts:54`, on `@nielspeter/eess/internal` only). The one function that writes a
  recorded call into a plan (`chainToPlan`, `packages/core/src/native-seam.ts:1444`) writes its arguments as
  written while the process stands in that folder, so a plan there is what it was; from another folder it
  writes each path the call reads from where the process stands (`packages/core/src/native-seam.ts:75`):
  `../a/d.mmd`, `../a/g`. An absolute path stays as written. `features()` says which of its arguments is the
  path (`packages/gherkin/src/native.ts:92`: the `cwd`, and the folder itself where none was given),
  `diagram()` too, for an input that was read from a file (`packages/mermaid/src/native.ts:235`), and
  `corpus()` (`packages/md/src/corpus.ts:93`).
- **eess-ts.** `project()` and `workspace()` record the tsconfig paths as they resolved when called
  (`packages/ts/src/core/project.ts:54`), the resolution `project()` already made one line below for its
  cache. eess-ts reads a recorded tsconfig path in several places of its own, not only through `chainToPlan`,
  and the engine joins the path to the request's folder, so nothing it answers depends on the spelling. This
  also settles the kept value: whichever spelling came first, the recorded path is the same.
- **eess-crossvalidate** is unchanged: it writes its inputs through the kernel's `toPlan`, so each input is
  judged in its own folder, two inputs made in two folders too.

- **The command lines' own input, the rule files** (the review of the fix, its S1). `eess-ts` and
  `eess-mermaid` each have a loader of their own, and both looked for a rule file when its turn came, so a rule
  file that calls `process.chdir` as it loads moved where the next was read from: with a file of the same name
  there, `eess-ts check mover.rules.ts plain.rules.ts` judged that file and exited 0. Every rule file is now
  looked for from the folder the run began in, read once before the first loads
  (`packages/ts/src/cli/load-rules.ts:36`, `packages/mermaid/src/cli/load-rules.ts:55`): `check`,
  `check --fix`, `baseline`, `doctor` and `explain`, and the config's `rules` list, which is the same list. The
  kernel has no loader of rule files. A name in a message is as written, as before.
- **The command lines stand in the folder the run began in** whenever they hand control to a rule file or to a
  rule (`standIn`, `packages/core/src/cli-config.ts:295`): before each rule file loads, before each rule is
  judged, and when the run ends. A rule file may move the process for as long as it runs; the next rule file
  and the rules judged after it do not inherit it, so a relative `project('tsconfig.json')` in any rule file
  is the one of the folder the command was run in. The person ran the command there, and no rule file of
  theirs asked for another folder's project knowingly. A folder that is gone by then is Node's own error:
  the rule file is reported as not loaded, or the run stops; never a run in another folder. Watch mode is the
  same: each run ends where it began, so the next begins there.
  - **Its limit:** the folder is one for the whole process, so standing in it holds only until control is
    given away. A timer one rule file left (`setTimeout(() => process.chdir('../b'), 0)`) moves a later rule
    file whose body awaits at top level before it names its project, and that run exits 0:
    [bug 0991](../0991-a-timer-of-one-rule-file-moves-a-later-one-that-awaits.md), High, not fixed.
  - **What it changes for a rule file that moves on purpose:** its move lasts through its load, not through
    its rules. A rule file that calls `process.chdir()` as it loads, and whose own predicate, condition or
    lazily made value reads a relative path as it is judged, read from the folder it moved to and now reads
    from the folder the command was run in (or throws where no such file is there). A move made inside the
    file's exported function, or by a module it imports, is still within its load, and what is made there
    is made where the file moved. Keeping each file's own folder for its own rules is the other design: a
    decision, not made here.

**Found while fixing, the same defect on one more input, and fixed here:** a binding of eess-crossvalidate
read a `corpus()` again from its recorded call, as it reads a project. So a corpus made with no `cwd`, or a
relative one, was the corpus of the folder the process stood in when the binding ran. eess-md's own rules judged the
right documents in the table's rows (and are wrong in two other cases, below);
`scenarioCitationsResolve`'s row was wrong for both of its inputs.

What was to settle, as settled:

- **Where the folder is carried:** in the recorded call, never in the plan while the process stands in the
  making folder. No recorded case holds a relative path in a `project()` or `workspace()` step (0 of 5,605
  under `native/conformance/cases`; all are absolute and as `path.resolve` leaves them), so every recorded
  plan and answer is what it was.
- **The reported paths.** In the making folder a finding's `file` is what it was. After a change of folder:
  eess-ts's is absolute, as before, and the terminal shows it from where the process stands
  (`../a/src/x.ts`); eess-gherkin's with no `cwd`, or an absolute one, is absolute, as before; with a relative
  `cwd`, and eess-mermaid's, it was the path under the making folder (`g/x.feature`, `d.mmd`), which from
  another folder names another file or none, and is now the path from where the process stands
  (`../a/g/x.feature`, `../a/d.mmd`).
- **The other hosts.** The Python host of eess-py keeps its project's folder its own way, on the branch
  `eess-py`, not yet on `main`. The Python builders of the other dialects are on that branch too, and need
  this rule there: not done here, see the ledger.
- **`project()`'s kept value:** see eess-ts above.

Left as they are, and said:

- **eess-md is not right after a move, and is not fixed here.** A corpus made with a relative `cwd` passes
  over another folder's waiver and another folder's pointed file, and its relative `file` names the other
  folder's document: [bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md), High. Both
  reads are in the Rust kernel and engine.
- Nothing holds the rule for the next making call:
  [bug 0990](../0990-no-gate-holds-that-a-value-keeps-the-folder-it-was-made-in.md).

Two limits, as before the fix: a value whose files are gone is refused or fails, and eess-mermaid's refusal
then names the wrong cause (a path that names no file is read as a diagram's own text). And a process whose
working directory is deleted cannot ask the engine anything: Node's own error.

## Verification

- [x] Red test written first, through `.check()` and `.violations()`, each red on the code before the fix (7
      of 8, 5 of 6, 3 of 6 and 6 of 6 tests) and green after:
      `packages/ts/tests/core/a-project-keeps-its-folder.test.ts` (`project()` and `workspace()`),
      `packages/gherkin/tests/a-set-keeps-its-folder.test.ts` (with and without `cwd`),
      `packages/mermaid/tests/a-diagram-keeps-its-folder.test.ts`,
      `packages/crossvalidate/tests/a-binding-keeps-its-inputs-folders.test.ts` (both presets, inputs of two
      folders, and the corpus alone).
- [x] The same value judged in the empty folder `c` fails as in `a`: in each of the four files.
- [x] eess-md's rows stay as they are: `packages/md/tests/a-corpus-keeps-its-folder.test.ts`, green before
      and after. It covers which documents are judged, and neither a waiver nor a pointer's target
      ([bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md)).
- [x] `project(<absolute>)` after `project('tsconfig.json')` in one process: the same answer as before it, and
      in the other order (the first was red, the second green before the fix).
- [x] A value made after the change of folder answers for the new folder: in each file.
- [x] The recorded host cases replay unchanged (`native/conformance/replay/ts-host-cases.mjs`,
      `md-host-cases.mjs`).
- [x] The rule files of a run are found from the folder it began in, through the built command lines, exit
      code and summary both: `packages/ts/tests/cli/rule-files-are-found-before-any-loads.test.ts` (4 of 5 red
      before: `check` by arguments and by the config's list, `check --fix`, `doctor` and `explain`) and
      `packages/mermaid/tests/cli/rule-files-are-found-before-any-loads.test.ts` (`check` both ways, exit 0
      and "0 failing" before). In the same two files, the review's own two rule files, each with a relative
      `project('tsconfig.json')` or `diagram('d.mmd')`: exit 0 and "0 failing" before the command lines stood
      in the run's folder (3 of 9 and 1 of 4 red), green after; and a rule that moves the process as it is
      judged.
- [ ] deferred→[bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md): eess-md's
      two false passes after a move, and its relative `file`.
- [ ] deferred→[bug 0991](../0991-a-timer-of-one-rule-file-moves-a-later-one-that-awaits.md): a timer of one rule file and a later one that awaits.
- [ ] deferred→[bug 0990](../0990-no-gate-holds-that-a-value-keeps-the-folder-it-was-made-in.md): a gate for
      the rule.
- [ ] deferred→[plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md): the Python
      builders of eess-ts, eess-gherkin, eess-mermaid, eess-md and eess-crossvalidate are on the branch
      `eess-py`, not on `main`, and write the same plans: the rule is theirs to hold there.

Deferred: [bug 0991](../0991-a-timer-of-one-rule-file-moves-a-later-one-that-awaits.md),
[bug 0989](../0989-after-a-move-a-corpus-with-a-relative-cwd-passes-over-another-folders-files.md),
[bug 0990](../0990-no-gate-holds-that-a-value-keeps-the-folder-it-was-made-in.md),
[plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
