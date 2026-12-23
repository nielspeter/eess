# Bug 0971: a rule answers for another folder after the process changes folder

## Status

- **State:** Draft — reproduced on `main` (2608c442) and on the published packages, 2026-12-23; no red test, not
  fixed.
- **Severity:** High — **false green**: a rule made over a folder that holds the drift passes, because it is
  judged over the files of the folder the process stands in when `.check()` runs.
- **Origin:** a review, which reported it for eess-gherkin. Measured here for each dialect: eess-ts, eess-mermaid
  and eess-crossvalidate do the same; eess-md does not.
- **Reported:** 2026-12-23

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
- `project()` keeps what it made by its absolute path (`packages/ts/src/core/project.ts:63`), and the kept value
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
([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)): the engine makes
the value again from the call that made it. The host records that call with its arguments as written, and sends
`process.cwd()` anew with every request (`packages/core/src/native-seam.ts:531`). The engine reads a relative
path from that folder:

- eess-gherkin: `features(options)` is recorded with the caller's options (`packages/gherkin/src/native.ts:116`),
  and the root goes along only where `cwd` was given, as given (`packages/gherkin/src/native.ts:91`). At judging,
  `load_call` reads the roots from the run's folder (`native/crates/eess-gherkin-native/src/plan.rs:54`, called
  at `native/crates/eess-gherkin-native/src/plan.rs:212`).
- eess-ts: `project(tsConfigPath)` is recorded with the path as passed (`packages/ts/src/core/project.ts:60`),
  one line above the line that makes it absolute for its own cache. The engine joins it to the run's folder
  (`native/crates/eess-ts-native/src/loading.rs:61`). `workspace([…])` is recorded the same way
  (`packages/ts/src/core/project.ts:274`, `native/crates/eess-ts-native/src/loading.rs:58`); not run here.
- eess-mermaid: `diagram(input)` is recorded with its input (`packages/mermaid/src/native.ts:248`) and loaded
  again in the run's folder (`native/crates/eess-mermaid-native/src/plan.rs:190`).
- eess-crossvalidate takes the values of those three and judges them by their recorded calls, in the run's folder
  (`native/crates/eess-seam/src/crossvalidate.rs:66`).
- eess-md is right because a corpus is read once, when `corpus()` is called, and the engine holds what it read
  (`packages/md/src/corpus.ts:105`): a rule is judged over that, whatever folder the process stands in.

## Why it matters

A rule file's value is often made once, at the top of a module, and judged later: in a test that runs after
another test changed folder, in a runner that visits several packages in one process, in a script that enters a
folder before it checks. Each of those can judge the files of another folder under the name of the first and
pass, and nothing in the output says which folder was read: the findings and the summary carry relative paths.
How often adopters change folder between the two was not measured.

## Fix

Not built, not decided. What it must hold: **a value keeps the folder it was made in.** A rule over
`features({ roots })`, `project('tsconfig.json')` or `diagram('d.mmd')` made in `a` gives `a`'s answer wherever
the process stands when it is judged, and where `a`'s files are gone it fails or refuses, never passes over
another folder's.

To settle in the design:

- where the folder is carried: in the recorded call (the path made absolute, or the folder beside the arguments)
  or in a value the engine holds, as eess-md's corpus is. The recorded cases compare plans, and a plan that
  holds an absolute path names the machine it was recorded on;
- the reported paths: a finding's relative path is relative to the folder of the value, or of the run;
- the other hosts write the same plans
  ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)), and their processes change folder as
  Node's does;
- `project()`'s kept value, so that its answer does not depend on which spelling of the path came first.

## Verification

- [ ] Red test written first, through `.check()`: for eess-gherkin (with and without `cwd`), eess-ts
      (`project()` and `workspace()`), eess-mermaid and the two eess-crossvalidate presets, a value made in
      `a` and judged after `process.chdir()` to `b` fails as in `a`. Red today for each.
- [ ] The same value judged in the empty folder `c` fails as in `a`.
- [ ] eess-md's rows stay as they are.
- [ ] `project(<absolute>)` after `project('tsconfig.json')` in one process: the same answer as before it.
