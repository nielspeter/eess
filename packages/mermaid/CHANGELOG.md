# @nielspeter/eess-mermaid

## 2.0.0

### Major Changes

- 9f47de8: **Breaking (@nielspeter/eess):** a waiver comment that waives nothing is now an error of the rule it names, so **a check that was green can turn red, though you changed nothing.** `// eess-exclude <rule id>: <why>` (in Python `# eess-exclude …`, in Markdown `<!-- eess-exclude … -->`, between two JSX tags `{/* eess-exclude … */}`, or a block from `eess-exclude-start` to `eess-exclude-end`) excuses a finding of that rule. Where the rule has no finding there, the comment excuses the next violation written under it. In 1.x that was told to nobody, or by a line on stderr.

  **Upgrade the eess packages together, and delete the comment, unless another run needs it.** [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go and shows what a run says. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#inline-exclusion-comments) has each way it comes about with its way out, when a comment is in use and only this run does not know it, and which files are searched.

  Beside it:
  - The line `Exclusion comment for '<id>' at <file>:<line> suppressed nothing` on stderr is gone; the error is said in its place.
  - A waiver with no reason that waives nothing is this one error. It was said as "This exclusion states no reason … it is silently suppressing a real finding", which was not true of it. A waiver with no reason over a finding is the error it was.
  - eess-md's `adrEnforcement` (Python: `adr_enforcement`) now tells the run what its waiver comments removed: those findings are counted in the run's "N findings suppressed" and in the JSON report's `commentSuppressed`, as every other rule's are.

- f84fd3f: **Breaking (@nielspeter/eess):** an entry of `.excluding()` that matches no finding of its rule is now an error of that rule, and `silent()` takes a reason. So **a check that was green can turn red, though you changed nothing.** An entry says that a finding is accepted. Where there is none, it excuses the next finding it matches. In 1.x that was a line on stderr, `Unused exclusion '…'`, and the run passed.

  **Run 2.0 before you write a single reason.** An entry with a reason is told to nobody again, true or not, so whoever begins with the reasons keeps every dead entry. [Migrating to 2.0](https://github.com/nielspeter/eess/blob/main/docs/migrating-to-2.0.md) says in which order to go, and shows what a run says, how to see that the entry is right and the rule looks at too little, and what to do with one list for several packages. [The guide](https://github.com/nielspeter/eess/blob/main/docs/violation-reporting.md#an-exclusion-that-excludes-nothing) has each way it comes about, with its way out.

  **`silent(pattern, reason)`.** The reason is required. `silent('x')` no longer type-checks, in TypeScript or in Python; it still runs, declares nothing, and the entry is judged like any other.

  Beside it:
  - An entry that matches a finding another entry of the list takes first is in use. It was called unused.
  - An exclusion of a finding that nothing may suppress is no longer called stale.
  - eess-md reads `silent()`, which it refused. On Node, `silent` is now exported by each package whose rules take `.excluding()`; `@nielspeter/eess-md`, `@nielspeter/eess-gherkin` and the entries of `@nielspeter/eess-crossvalidate` that export `correspondence` did not.
  - `.expectAllExcluded()` is as it was. With this, a rule that declares it and passes has an exact list: every finding is excused, and every entry excuses one.

### Minor Changes

- 96226fa: **The rules of eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate say how much they looked at too**, in the lines that a run ends with and in `rules` of `--format json`. A rule over documents whose folder had been renamed, so that it found one document of 164, passed in the same words as before:

  ```
  ✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
    what each rule looked at:
      1 of 164 documents: `plans/have-a-state`
      3 of 214 rows: `plans/board-is-linked`
      ADR index row (28) and ADR file (28): `spec/adr-index`
  ```

  - **A rule that compares two sides says how many each holds**, by the label that you gave it: `correspondence()`, `crossProject()`, `adrCitationsResolve()` and `diagramMatchesCode()`. Look at it where a rule asks one direction: that the other side has fallen to one is no finding, and here it shows. In the JSON the entry has `sides`, `[{ "label", "count" }, …]`, beside `examined`.
  - **`rows()` says of how many rows there are in all tables**, for a table that has lost its heading is not in what the rule names.
  - `adrEnforcement()` and `honestyAtClose()` have an entry for each of their rules, by the id that its findings have.
  - **`eess-mermaid check` ends with the lines as well.** Its `--format json` writes a document for each rule that fails, and that has the rule's own entry.
  - `(1 other rule does not say)` is now a rule of a builder class that you wrote.

  No finding and no exit code changes. Update the eess packages together for it.

### Patch Changes

- 58c4235: **The first example of the README runs.** eess-mermaid's was refused, as a rule that asserts nothing: the words about a name select classes there, and assert nothing. It says now that every class named `…Repository` is marked `<<repository>>`. eess-md's named two frozen folders, and was refused in a project that has none. eess-ts's had no import, and the report under it was not what a run prints.
- Updated dependencies [602c9bd]
- Updated dependencies [64d1556]
- Updated dependencies [6598711]
- Updated dependencies [811cb60]
- Updated dependencies [05f114b]
- Updated dependencies [614dd17]
- Updated dependencies [9f47de8]
- Updated dependencies [f84fd3f]
- Updated dependencies [628b10b]
- Updated dependencies [96226fa]
- Updated dependencies [dc57d9b]
  - @nielspeter/eess@2.0.0

## 1.1.3

### Patch Changes

- 7883872: Every request to the native engine now says which form of its answers this package reads. Nothing you see changes. It is what lets a later engine tell an older package from a newer one, and answer it in a form it reads, or refuse by name, where until now it could be misread (plan 1203). Update the eess packages of a project together: a release before this one says nothing, and is answered in the first form.
- Updated dependencies [a9fe802]
- Updated dependencies [fbafe04]
- Updated dependencies [42efbcc]
- Updated dependencies [96ae59a]
- Updated dependencies [62d556d]
- Updated dependencies [b488a62]
- Updated dependencies [5d6d991]
- Updated dependencies [f33d9b5]
- Updated dependencies [e8bfaba]
- Updated dependencies [d014fc0]
- Updated dependencies [b653e32]
- Updated dependencies [7883872]
- Updated dependencies [1696814]
- Updated dependencies [a3b4928]
- Updated dependencies [5c5a5c7]
  - @nielspeter/eess@1.4.0

## 1.1.2

### Patch Changes

- 4891913: **`check --watch` sees an edit saved while its first run goes on** (bug 1177). The watch began when the first run had ended, so its `✓` stood over a file that breaks a rule until the next save. It begins before that run now, and such an edit is run for as soon as the run ends, as in every later run.

  **A check that was green can turn red** by it, while you watch: an error in the first run that is no finding, such as a `--baseline` file that is not JSON, is printed. Before, the watch said `Watching for changes...` and nothing else.

  **A rule file that writes a watched file on every run now runs without end from the start.** It did before from your first edit on; the watch sees what the first run writes too now. Write the file only when its text differs, or outside `watchDirs`.

- Updated dependencies [4a0f468]
- Updated dependencies [5cf0a98]
- Updated dependencies [4891913]
- Updated dependencies [16c7cea]
- Updated dependencies [6fae4ab]
  - @nielspeter/eess@1.2.0

## 1.1.1

### Patch Changes

- a32982b: The package holds its `CHANGELOG.md`, so what a release asks of you can be read in `node_modules` (bug 1166).
- Updated dependencies [a32982b]
  - @nielspeter/eess@1.1.1

## 1.1.0

### Minor Changes

- 6ed8b5d: `correspondence()` and `files()` in Python (plan 1075). The kernel's own rule is written in Python as it reads
  in TypeScript: `correspondence(left=, right=, key_by=, match_by=, suggest=)` with `be_complete()` and
  `preserve_relations()`, each side a selection (`SelectionDict`: its `elements`, its `label` and `identify`), and
  eess-crossvalidate's `files()` makes a selection of the files a glob names. It is a rule like any other, judged
  by `check()`, `warn()`, `violations()` and `eess check`. A function of the author's in it answers of every
  element it is asked about: what it raises, `CannotJudge` too, and an answer of another kind refuse the rule by
  name, and no element is passed over for it.

  A side may be what a rule selects: `select(label=, identify=)` among the filters of eess-md's, eess-gherkin's and
  eess-mermaid's rules hands back the elements they admit, each the dialect's own record, and refuses by name where
  a filter cannot judge one.

  Nothing of the npm packages changes: the builders are Python's. The versions move because a Python
  distribution has the version of the npm package it belongs to: `eess` gains the rule, `eess-crossvalidate`
  gains `files()`, eess-md, eess-gherkin and eess-mermaid gain `select()`, and each dialect hands the kernel's new names on (`SelectionDict` and `ElementInfo` are
  `eess`'s now, where eess-md had its own of the same shape), so each needs the kernel that has them.

### Patch Changes

- 846b76b: eess-py's README says what an adopter of 1.0.0 needed and did not find: which command installs it in a project that uv keeps from a lock (`uv add --dev eess-py`, or `uv add --group test eess-py` where CI installs that group; the next `uv sync` removes what `uv pip install` put there), that `.rule()` takes `docs=` and where it is shown, that a glob takes alternatives in braces (`do_not_reside_in("app/{db,migrations}.py")`), what the line "the rule that looked at least" is for, and what a waiver with no reason and a waiver left over a clean line do. The package's code is unchanged. It is a `patch` and not `none` because the README is the page PyPI shows, and it is the page that misled the first adopter: with `none` it would stay up until something else shipped.

  The Python packages say what "Beta" promises, where they said "in the making: what a rule says may still change": a fix can turn a run that was wrongly green red in any release, and each such change is named in the changelog; anything else that changes what a rule says is a major version. That is on the pages PyPI shows for `eess-py`, `eess-md`, `eess-gherkin`, `eess-mermaid` and `eess-crossvalidate`, and each one's summary line says "Beta". Nothing an npm consumer of the four `@nielspeter` packages can observe changes: the bump is for their Python pages.

- Updated dependencies [3bb8523]
- Updated dependencies [6ed8b5d]
- Updated dependencies [06cc653]
- Updated dependencies [d1a1ad4]
  - @nielspeter/eess@1.1.0

## 1.0.2

### Patch Changes

- 6db54c5: A regular expression with a repeated group inside a repeated group is now matched as JavaScript
  matches it (bug 0905). Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and
  `@nielspeter/eess-binding` 1.0.4, and every dialect on them), such a pattern could:
  - **match a name it does not match.** `/^(?:(?:aa|a)?){2}$/` takes at most four letters, and
    `classes(p).that().haveNameMatching(…)` with it also selected a class `aaaaa`. In a selector the rule
    then judged a subject it should not have; in a condition it passed a name it should have reported; in
    `.excluding()` it waived another finding.
  - **never end.** `/(?:(a|)?)*b/` over a class `aaaac`, or `/^((app|lib|)?\/?)*\.txt$/` over
    `app.models`: the run hung and its memory grew, naming no rule and no pattern.
  - **miss a name it matches**, rarely.

  **A check that was green can turn red, and one that was red can turn green.** Who is affected: a rule
  whose pattern has a group with `*`, `+`, `?` or `{…}` that holds another such group, where the inner
  one can match in more than one way or can match nothing. So is a path glob with one extglob inside
  another, such as `+(b|?(*(a)|b))`; other globs are not. `resideInFile('**/src/+(b|?(*(a)|b)).ts')` over
  a project with a `src/aac.ts` never ended; it now passes that file over, as picomatch does. Any other
  pattern answers as before.

  **What to do now:** upgrade and run your checks. A new finding under such a rule was hidden before; one
  that is gone came from the wrong match. A pattern that is slow in JavaScript itself, such as
  `/(a+)+$/`, is still slow here.

  eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.

- 80311aa: A rule judged after the process changed folder now answers for the folder its project, feature set or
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

- Updated dependencies [6f5a5f6]
- Updated dependencies [6db54c5]
- Updated dependencies [576c2a7]
- Updated dependencies [80311aa]
  - @nielspeter/eess@1.0.5

## 1.0.1

### Patch Changes

- 4c0393e: eess-mermaid's reads of a parsed diagram (`parseDirectives`, `validateReferences`, `collectClasses`,
  `collectRelationships`, `collectEntities`, `collectErRelationships`) ask the engine once per diagram,
  at the first read, and answer every later read from what it kept (bug 0708): about 1 to 4 µs a read
  where each parsed the diagram again (47 to 72 µs). A parse costs what it did. Answers do not change, and
  each read hands back its own copy.
- Updated dependencies [4c0393e]
- Updated dependencies [4c0393e]
  - @nielspeter/eess@1.0.1

## 1.0.0

### Major Changes

- 6decf3e: **Breaking (@nielspeter/eess):** every rule of every dialect is judged by eess's native engine, a
  compiled library the kernel loads from its new dependency `@nielspeter/eess-binding` (0.1.0). No
  JavaScript engine is left to judge in its place. Verdicts, findings and reports are the same as
  before.
  - `@nielspeter/eess-binding` installs the library for your platform through its optional
    dependencies. This release ships it for Linux on x64 and arm64 with glibc, and for macOS on arm64.
    An install that leaves optional dependencies out (`npm ci --omit=optional`, `--no-optional`)
    leaves the library out too.
  - Where no library loads (another platform, such as Windows, macOS on Intel or Linux with musl, or
    an install without optional dependencies), every rule fails with an `ArchConfigError`,
    `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found, the
    platforms the release ships and what to do. No rule passes without being judged.
  - The library is loaded at the first rule a process runs, not when eess is imported.

  To migrate: run eess, locally and in CI, on one of those platforms with optional dependencies
  installed; in CI, a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one. Getting
  Started's "The native library" says how to check an install.

- 6decf3e: **Breaking (@nielspeter/eess-mermaid):** diagrams are parsed and judged by eess's native engine,
  which `@nielspeter/eess` loads from `@nielspeter/eess-binding`; the langium grammar is
  deleted, and `langium` is no longer a dependency. Verdicts, findings and reports are the same as
  before.
  - The parser API hands back plain objects: `parseClassDiagram`, `parseErDiagram`, `collectClasses`,
    `collectRelationships`, `collectEntities`, `collectErRelationships`, `parseDirectives`,
    `validateReferences` and a diagram's `ast` give every member you read of langium's nodes (`$type`,
    names, members, relationships, a reference's `$refText`), in langium's order. Langium's own
    members are gone: `$container`, `$containerProperty`, `$containerIndex`, `$cstNode` (and with it a
    node's position), `$document`, and a reference's `ref`.
  - On a platform the release ships no library for, every rule fails with
    `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
    platforms the release ships.
  - How often, and in what order, a `satisfy()` function is called is not promised: it is asked step
    by step. A pure function sees no difference.

- 6decf3e: **Breaking:** a rule whose `.excluding()` suppresses every violation it found now fails, with an
  unsuppressable configuration finding, unless the rule declares it with the new
  `.expectAllExcluded()` (bug 0233). Before, such a rule passed and said nothing, and a catch-all
  exclusion (`.excluding(/.+/)`) passed whatever the code did. Every builder of the family has the
  declaration (`TerminalBuilder` in `@nielspeter/eess`, and eess-ts's builders), so the change reaches
  eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate rules too.

  ```text
  this rule found 2 violation(s) and its .excluding() suppressed every one of them, so its pass
  reports nothing it found; an exclusion that matches everything would keep it passing whatever the
  code does. If each excluded finding is an exception you accept, declare it with
  .expectAllExcluded(); otherwise narrow the exclusions to the findings you mean to accept.
  ```

  What to do: on an allow-list rule (`modules(p)….should().notContain(…).excluding('the one file
allowed to')`) whose every current finding is an accepted exception, add `.expectAllExcluded()`
  after `.excluding(…)`; a finding no exclusion matches still fails the rule. A rule that finds
  nothing, or whose exclusions leave a finding, is not affected. `silent()` does not stand in for
  the declaration.

- 6decf3e: **Breaking:** legacy names and compatibility copies are removed. None of them did anything the form
  named below does not:
  - **@nielspeter/eess-ts:** `/presets` no longer re-exports the kernel's preset seam. Import
    `dispatchRule`, `finishPreset`, `validateOverrides` and the types `PresetReportOptions`,
    `ReportMode`, `CollectResult`, `RuleSeverity`, `PresetBaseOptions` and `PresetDelivery` from
    `@nielspeter/eess-ts`; the presets themselves stay on `@nielspeter/eess-ts/presets`.
  - **@nielspeter/eess-md:** the type `TableRowContext` is removed; write `MdRow`, which it was.
    `/internal` no longer exports `unterminatedFence`, `SetAside` or `ParseMemoStats`.
  - **@nielspeter/eess-mermaid:**
    - `fromDiagram()` and its types `BridgeOptions`, `BridgeOutput`, `BridgeRule`,
      `BridgeRuleAllowedEdge`, `BridgeRuleForbiddenEdge` and `BridgeRuleInheritance` are removed. Bind
      a diagram to code with eess-crossvalidate's `diagramMatchesCode`.
    - `MermaidUnitParseError` is `MermaidParseError`, and its message starts
      `eess-mermaid parse failed:` where it started `MermaidUnit parse failed:` (so do the findings
      that quote it, in eess-mermaid and eess-crossvalidate). It is exported from the root only.
    - The command line no longer looks for `mermaidunit.config.ts` or `mermaidunit.config.js`; name
      the file `eess-mermaid.config.ts` or `eess-mermaid.config.js`.
  - **@nielspeter/eess:** `/internal` no longer exports 14 names nothing in the family imports
    (`commentSuppressionNotice`, `suppressionNotice`, `SharedCliConfig`, `assertHomogeneous`, `kleene`,
    `negatedTest`, `negatedTwoValued`, `combinedTest`, `matcherOf`, `Door`, `nativeFiltered`,
    `nativeExecuted`, `NativeRunState`, `NativeFilterContext`), nor the 41 helpers the TypeScript
    engine shared through it, whose work the native kernel now does: `activeNotice`, `assertionLessViolation`, `bold`, `commentSuppressions`, `countDeclaredGlobs`, `cyan`, `dim`, `disambiguateIdentities`, `discoverIdentityRoot`, `discoverNamedRepository`, `escapeGitHub`, `evaluateConditions`, `globTextFault`, `gray`, `hashViolation`, `identityCollisions`, `isAnchored`, `isFaultPosition`, `isProjectRelative`, `isSilent`, `marksAssertsCardinality`, `normalizeIdentityText`, `notExistCondition`, `pathSuffixIndex`, `portableSubjectOf`, `portableTokens`, `recordCommentSuppression`, `recordEdgeCoverage`, `red`, `remedyRepeatsMessage`, `repoRelativeCorrection`, `resetDiffDisclosureForTests`, `resetIdentityCollisions`, `severityFor`, `toPortablePath`, `toPosix`, `undecidedViolations`, `uniqueByCondition`, `UNSUPPRESSABLE_MECHANISMS`, `walkFiles` and `yellow`.
  - **@nielspeter/eess-crossvalidate:** a diagram that does not parse is reported with the new
    message above.
  - **@nielspeter/eess-crossvalidate** and **@nielspeter/eess-gherkin** ship these breaks to whoever
    installs them, through their dependencies on the packages above.

  To migrate: a rule file or tool that imports one of them fails to load or compile, naming it;
  change the import or the name as above. Verdicts do not change.

- 6decf3e: `check --watch` re-runs when a folder is moved or renamed into, out of or within a watched directory, and after a watched file (a rule file) is saved by renaming a new file over it, as many editors save (bug 0676). A moved folder was reported by its own name, which no file pattern matches, and on Linux the events of the files a moved-in folder brings were dropped; a watched file was watched by its inode, so after such a save no later edit was seen until the watch was restarted.

### Patch Changes

- Updated dependencies [092c257]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
- Updated dependencies [6decf3e]
  - @nielspeter/eess@1.0.0

## 0.10.0

### Minor Changes

- fa31494: **Breaking (@nielspeter/eess):** a check whose input loaded nothing reports it instead of passing over nothing (spike 0640; bugs 0477, 0584, 0594).
  - A `Selection` carries `sourceEmpty: true` when the source it was selected from loaded nothing at all. The kernel's and eess-ts's `select()` set it: a builder whose `sourceEmpty()` says so (eess-md's builders over an empty corpus), and an eess-ts project that loaded no source file. A hand-built selection without it is unchanged.
  - `correspondence()` over such a side reports the empty source, once, as an unsuppressable finding: under the rule when the join examined nothing, as `emitter/source-empty` beside what it did examine. Two loaded sides that select nothing still pass, as an absence join over nothing does.
  - eess-crossvalidate: `diagramMatchesCode`, `adrCitationsResolve` and `embeddedDiagramsMatchCode` over an empty corpus or project report the empty source, once per preset; they passed. `scenarioTestsResolve` and `scenariosCovered` report a project that loaded no source file even under `expectEmpty: true`, and `scenarioExemptionsCurrent` reports it beside the exemptions it counted; all three passed.

  To migrate: a run that turns red here was passing over an input that never loaded. The finding does not yet name which input (bug 0641): check each input the rule or preset takes (the tsconfig's `include`, the corpus roots, the diagram) and fix the one that loaded nothing, not the declaration. A selection you build yourself is unchanged; set `sourceEmpty: true` on it when your loader found nothing.

- e651544: **Breaking (@nielspeter/eess):** an unsuppressable configuration finding, or a configuration error, now fails the three kernel paths that used to let it pass (bugs 0577, 0586, 0595). Each was a false green.
  - A preset under `report: 'warn'` (`finishPreset`) throws every finding that carries `bypassFilters`, as a builder's `.warn()` already did. It used to print such a finding and return, so the run exited 0. Ordinary violations under `warn` are still printed and returned. Every preset in the family ends in `finishPreset`, so this reaches every dialect's presets.
  - `collectViolations` rethrows anything a rule's `check()` throws that is not an `ArchRuleError`: an `ArchConfigError` such as an unknown report mode, or a bug in the rule. It used to return no violations for a rule that refused to run. It now recognises an `ArchRuleError` by its structure (`isArchRuleError`), so a second kernel copy's violations are kept instead of dropped.
  - `generateBaseline` still writes the baseline for every finding it can accept, then throws an `ArchRuleError` naming each configuration finding it left out, as `eess-ts baseline` writes, prints and exits 1. It used to leave them out without a word.

  To migrate: a run that turns red here was reporting green over a broken instrument; fix what the finding names. eess-ts's own `collectViolations` and `generateBaseline` are unchanged.

### Patch Changes

- Updated dependencies [fa31494]
- Updated dependencies [e651544]
  - @nielspeter/eess@0.12.0

## 0.9.3

### Patch Changes

- 4451727: Depends on `@nielspeter/eess` 0.11.0, whose waiver scan reads a file that a dialect registered as text (ADR-024) from that text, never from the disk. A file on disk is read as before. None of this package's own code changes.
- Updated dependencies [a55b355]
  - @nielspeter/eess@0.11.0

## 0.9.2

### Patch Changes

- ee9903f: Depends on `@nielspeter/eess` 0.10.1, whose run-level collapse of a repeated configuration finding no longer says "this one option generated N rules that cannot enforce anything" (bug 0461). None of this package's own code changes.
- Updated dependencies [c9990ed]
  - @nielspeter/eess@0.10.1

## 0.9.1

### Patch Changes

- 1be9ca3: The text output carries the rule id (bug 0606, in the kernel). `eess-mermaid check` and eess-gherkin's rules print through the kernel's formatter, so their terminal output prints `Rule: <ruleId> — <description>` for a rule with an id, and the plain format prefixes `[<ruleId>] `. None of their own code changes. A caller that parses the text output must expect the id.
- Updated dependencies [c7dbd2d]
- Updated dependencies [4aabc59]
- Updated dependencies [efd91e5]
  - @nielspeter/eess@0.10.0

## 0.9.0

### Minor Changes

- 87f0643: **Breaking:** a `correspondence()` counts as examined only what its checks read (bug 0400). A one-way `beComplete()` counts the side it checks, a `beComplete()` in both directions counts both sides, and `preserveRelations()` counts the left elements it compared. It used to count both sides whatever the direction, so a `left-to-right` check whose left side was empty passed with `.expectNonEmpty()` declared, because the right side's elements counted as evidence; and `.expectEmpty()` on such a check expired when the side it never reads grew. Now `.expectNonEmpty()` reds over an empty checked side, and `.expectEmpty()` holds while that side is empty. Without a declaration, a one-way check over an empty checked side still passes, as an absence assertion satisfied by emptiness, and so does a `preserveRelations()` whose non-empty sides share no key: `.expectNonEmpty()` is the only protection in both. To migrate: a rule that declared `.expectNonEmpty()` on a one-way check may now report its checked side empty, which was always true; a `preserveRelations()` whose sides share no key now examines zero; a `correspondence()` with no check chained now fails, reporting that it examined zero units, where it used to pass over non-empty sides having asserted nothing. eess-ts and eess-md re-export `correspondence()`, so a rule built through either sees the same change; eess-crossvalidate's `adrCitationsResolve`, `diagramMatchesCode` (with a one-way `completeness`) and `embeddedDiagramsMatchCode` are one-way correspondences and count the same way; only `adrCitationsResolve` takes `expectNonEmpty` (the others: bug 0544). eess-mermaid and eess-gherkin are named, at minor, because they depend on the kernel and ship its break to whoever installs them; their own rules do not change.

  `adrCitationsResolve(corpus, project, { expectNonEmpty: true })` (eess-crossvalidate) declares that the ADRs cite at least one test: zero citations is then a finding. Without it, zero citations passes, as before.

  `mergeCollectResults` declares the merged receipt empty when every member that ran declared, and at least one ran: a `notRun` member is absent and is not asked to declare. It used to require every member to declare, so a merge of one rule switched off beside members that all declared empty reported a pass without evidence. A merge whose members all never ran still declares nothing. This is the kernel's rule for every merge, so any eess-ts preset with a rule switched off and every other member declared empty now passes where it used to report a pass without evidence.

### Patch Changes

- Updated dependencies [8685289]
- Updated dependencies [87f0643]
- Updated dependencies [cc82d23]
  - @nielspeter/eess@0.9.0

## 0.8.1

### Patch Changes

- 94685a7: A dialect can now report why an absence rule (a `notExist()`, or any condition the kernel marks as satisfied by an empty selection) examined nothing: a new protected hook, `cardinalitySelectorFault()`, is asked after an empty source and before `.expectEmpty()`, so a broken selector is red even when declared empty (bug 0460). It is inert by default; eess-md's builders answer it. New on `@nielspeter/eess/internal` for dialect authors: `notExistCondition`, `globTextFault`, `repoRelativeCorrection`, and the types `SelectorFault`, `NotExistOptions`, `TextBase` and `GlobTextFault`. No root export changes; the hook's return type, `SelectorFault`, is on `/internal` only, so a dialect that overrides it imports it from there.

  A condition marked as asserting cardinality (a returned `notExist()`, a `correspondence` side) is now frozen. Assigning to one was never supported: `notExist().evaluate = () => []` kept the empty-selection exemption on a condition that checked nothing (bug 0462).

  eess-ts's `syntacticFault` now reads the kernel's glob-text rules; its signature and results are unchanged.

- Updated dependencies [e80aeb8]
- Updated dependencies [d6978d3]
- Updated dependencies [94685a7]
- Updated dependencies [9675402]
- Updated dependencies [27e7542]
- Updated dependencies [27e7542]
- Updated dependencies [7ef7a1d]
  - @nielspeter/eess@0.8.0

## 0.8.0

### Minor Changes

- cc215fe: `diagramKind` reads past a `%%{init}%%` directive closed mid-line

  **Breaking (@nielspeter/eess-mermaid, @nielspeter/eess-crossvalidate):** a build that was green can go
  red with no change of yours. The change is in eess-mermaid, and eess-crossvalidate's selection runs on
  it, so upgrading eess-mermaid alone is enough to see it.

  Fixes [bug 0429](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0429-diagramkind-reads-a-directive-closed-mid-line-as-open.md).
  A directive line that went on after its `}%%` — `%%{init: {"theme": "dark"}}%% %% note`, or the
  diagram's kind on the same line — was read as a directive still open, so `diagramKind` returned `''`.
  It now closes at the first `}%%`, as Mermaid's own parser does, and reads the rest of the line.

  In eess-crossvalidate, both Mermaid bindings select by `diagramKind`:
  - `tableErAgree` (`./md-mermaid-er`) now selects an `erDiagram` behind such a line, where it used to
    skip it without a word. Behind a one-line directive ended by a comment, or two directives on one
    line, it is compared, so drift it now sees goes red. With the kind on the directive's own line, or
    behind a multi-line directive, eess-mermaid's ER grammar does not parse it, so it is reported as a
    gap in that grammar rather than compared; put the directive and `erDiagram` on lines of their own
    to have it compared (the one-line case is bug 0433).
  - `embeddedDiagramsMatchCode` (`./md-mermaid`) now skips a sequence or other non-class diagram behind
    such a line, instead of reading it as a class diagram and reporting it.

- 65b9ce4: `mermaidParser()`: Mermaid's own parser for eess-md's `parseCodeBlocks` (plan 0413), so a corpus
  can say "every ` ```mermaid ` block parses" by the parser GitHub renders with.

  ```ts
  const parsed = await parseCodeBlocks(corpus, { language: 'mermaid', parser: mermaidParser() })
  codeBlocks(parsed).should().parse().check()
  ```

  - `mermaid` (11) and `jsdom` are new **optional** peers, loaded only inside a worker thread, so the
    host process never gets DOM globals. An adopter who never calls `mermaidParser()` installs and
    loads neither. Install: `npm i -D mermaid@11 jsdom` (about 179 MB).
  - A syntax error is reported on the block's Markdown line, mapped back through frontmatter,
    directives and comments; a block with a trailing `%%` comment claims no line. A misspelt or
    plugin kind, an empty block, a block with no kind after its preamble and an unclosed directive
    are `unrecognised`, each with its own remedy.
  - YAML that does not parse is `invalid`: on its line in the frontmatter, with no line in a node's
    `@{ … }` data.
  - A missing or out-of-range `mermaid`, a `package.json` with no readable version, a missing
    `jsdom` or dependency, a loader hook that loads a different `mermaid`, a worker that exits or
    hangs, and a throw that is not a syntax error are each
    one instrument finding naming its cause and how to clear it. A line canary reds when an installed
    `mermaid` stops agreeing with the line map, which is written for 11.17.2.

  Additive: nothing existing changes. eess-crossvalidate gains tests only.

### Patch Changes

- a7420c2: The family loads under Bun again

  Fixes [bug 0439](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0439-the-family-fails-to-load-under-bun-from-eess-0-5-1.md).
  From eess 0.5.1 on, importing most entries under Bun failed at link time with
  `SyntaxError: Export named 'registerHooks' not found in module 'node:module'`, including eess-md's
  `corpus()`, which has nothing to do with the CLI: the kernel imported `registerHooks` by name for the
  CLI's resolve hook, and Bun's `node:module` has no such export. The kernel now imports `node:module`
  as a namespace. All 28 published entries and both CLIs load under Bun 1.4.3, and CI checks that on
  every change (plan 0448). This is a load guard, not a claim: no package claims Bun support yet
  (ADR-020), and Node stays every package's runtime.

- Updated dependencies [a7420c2]
  - @nielspeter/eess@0.7.1

## 0.7.0

### Minor Changes

- 8fc6953: `diagramKind(text)` is exported from `@nielspeter/eess-mermaid`. It returns a Mermaid diagram's declared
  kind token (`erDiagram`, `graph`, `stateDiagram-v2`, …), reading past `%%` comments, `%%{init}%%`
  directives and `---` frontmatter, or `''` when none is declared. It is the one lexer for that question
  in the family; `eess-crossvalidate` used to keep its own copy.

  `tableErAgree` (`@nielspeter/eess-crossvalidate/md-mermaid-er`) now selects an `erDiagram` by its
  declared kind instead of the fence's first line. An ER diagram behind a `%%{init}%%` theme directive
  or `---` frontmatter used to be skipped without a word, so its drift from the property table passed.
  It is now selected, so a build that was green can go red with no change of yours. A themed diagram
  with a one-line `%%{init}%%` is compared. Two known gaps: the ER parser does not yet accept a
  multi-line `%%{init}%%` block or `---` frontmatter, so such a diagram is reported as not parsing
  instead of being compared.

  `@nielspeter/eess-crossvalidate` now requires `@nielspeter/eess-mermaid` `>=0.7.0`, the release that
  adds `diagramKind`. With an older eess-mermaid, its `md-mermaid` and `md-mermaid-er` entry points
  would fail to load.

- 16a5aec: **Breaking (@nielspeter/eess):** an exclusion comment (`eess-exclude`, `eess-exclude-start` /
  `-end`) is now read only in files the kernel can lex: JavaScript and TypeScript (including Vue and
  Svelte) and Markdown. In any other file, such as `.feature`, `.yml`, `.py`, `.mmd` or `.graphql`, no
  directive is read.

  This fixes a false green (bug 0419). Such files used to be read as if they were JavaScript, so `//`
  text inside a Gherkin doc string or a YAML block scalar, which is data and not a comment, was taken as
  a waiver and suppressed a real finding. Gherkin's own `#` comment was never read either.

  If a build relied on a waiver in one of these files, written with `//` or as `<!-- eess-exclude … -->`, its
  finding now reports again. There is no
  supported waiver syntax for these file types yet. Fix the finding, or narrow the rule's selection.

  Every dialect that reads exclusion comments through the kernel ships this break to its adopters,
  so each takes a minor bump: `@nielspeter/eess-ts` (for findings in files other than code), `@nielspeter/eess-gherkin`
  (findings in `.feature` files, fixed by this), `@nielspeter/eess-mermaid` (`.mmd` files) and
  `@nielspeter/eess-crossvalidate`. `@nielspeter/eess-md` reads only Markdown, which is unaffected; it
  is bumped only because it depends on the kernel.

### Patch Changes

- Updated dependencies [16a5aec]
  - @nielspeter/eess@0.7.0

## 0.6.0

### Minor Changes

- 7387aa8: `extendName`, `extend` and `notExtendStereotype` walk the diagram's inheritance and realization edges

  **Breaking — in both directions, on purpose.** Fixes
  [bug 0374](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0374-eess-mermaid-extend-reads-one-edge.md),
  under [ADR-017](https://github.com/nielspeter/eess/blob/main/adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md)
  rule 6: one word means one thing across the family, and `eess-ts`'s `extend` now means an
  ancestor at any depth.

  Until this release these read one relationship edge. In a diagram drawing `Base <|-- Mid` and
  `Mid <|-- Leaf`, `extendName('Base')` selected `Mid` and not `Leaf`. Now:
  - **`extendName(X)` selects more** — every class that reaches `X` through the edges.
  - **`.should().extend(X)` accepts more** — a grandchild of `X` passes, including one that
    only realizes a class extending `X` (`X <|-- Mid`, `Mid <|.. Leaf`).
  - **`.should().notExtendStereotype(s)` reports more** — an ancestor at any depth carrying `<<s>>`
    counts, not only the direct parent, and the message names the path to it.
  - **Under `not(…)` the first two reverse.**

  Which edges count is unchanged: inheritance and realization (`<|..`) alike, in either arrow
  direction. That `extend` also means "implements" in a diagram is
  [bug 0377](https://github.com/nielspeter/eess/blob/main/work/bugs/0377-eess-mermaid-extend-also-means-implement.md).
  A cycle drawn in the diagram ends the walk. See `docs/migrating-to-0.12.md`.

### Patch Changes

- Updated dependencies [b1335f5]
  - @nielspeter/eess@0.6.1

## 0.5.0

### Minor Changes

- 22bd95d: A path glob can name segments above the tsconfig root

  **Breaking (@nielspeter/eess, @nielspeter/eess-ts):** a path glob led by `**/` is now
  matched against a third spelling of each path — the path named from your **repository
  root** (the nearest `.git` or workspace marker above the tsconfig) — as well as the
  absolute path and the tsconfig-relative one.

  **Are you affected?** Yes if your checkout path contains a dot-segment
  (`~/.worktrees/…`, a cache directory, some CI workspaces) **and** any rule spells a
  `**/` glob naming a package directory, such as `'**/apps/api/src/**'`.

  **Find out before you upgrade.** Run your gates on the version you have and count the
  selectors reporting "can never match anything in this project". Those are the rules
  that go live. An adopter measured 61 of them in a dot-directory worktree against 0 in
  a plain one — and, worse, one rule that caught a planted import in the plain run and
  **passed** in the dot run.

  **When you upgrade:** run your gates and **read the new findings before you regenerate
  a baseline.** Regenerate first and you bake the vacuous pass in permanently.

  Fixes [bug 0348](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0348-a-glob-naming-segments-above-the-tsconfig-root-still-dies-under-a-dot-directory.md).
  `'**/apps/api/src/**'` — how a monorepo addresses its own packages — selected
  **nothing** under such a checkout, and the rule **passed**. Neither existing spelling
  could express it: the absolute path carries the checkout's dot-segment, which
  picomatch's default `dot: false` will not let `**` cross, and the tsconfig-relative
  path has `apps/api/` stripped off the front — the very segments the glob names.
  eess-ts 0.8.0 shipped
  [0339](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0339-globs-match-nothing-when-the-project-sits-under-a-dot-directory.md)
  as the fix for this symptom and covered only globs written relative to a package root.

  **What changes for you.** Under an ordinary checkout, nothing: the repo-relative path
  is a suffix of the absolute path and `**` crosses any dot-free segment, so the third
  spelling selects nothing the first did not — measured over a fixture rather than
  argued. Under a checkout with a dot-segment above the repository root, globs that
  silently matched nothing now match, so **a rule that was passing vacuously can start
  failing and a baseline can gain entries.** That is the defect being fixed, and it is
  why this is a break rather than a patch.

  A **project-relative** glob (`'src/**'`) is deliberately unchanged: that spelling means
  "relative to the project root", the project root is the tsconfig's directory, and giving
  it a second root would make one glob name two different directories in a monorepo. Only
  the `**/` spelling, which says "anywhere", reaches above the tsconfig.

  The third spelling is only as stable as your repository root. `.git` absent and no
  workspace marker — a Docker build, a `git archive` tarball, some CI source artifacts —
  resolves the package instead, and the spelling collapses onto the tsconfig-relative
  one. It is only ever additive, so nothing breaks; a rule can select differently in CI
  than locally.

  **API, for anyone building on the kernel:** `PathUniverse` gains two **required**
  fields, `repoRelativeFilePaths` and `repoRelativeParentDirs`, and `viewsFor` gains a
  **required** third parameter saying whether the matcher reads them. Both are required
  rather than optional on purpose — a caller that forgets would get the generous union,
  and a view the matcher has and the universe lacks reports a working rule as one that
  "can never match anything in this project". `viewsFor` ships from
  `@nielspeter/eess/internal`, so an external two-argument call no longer typechecks.

  The four sibling dialects are named at `minor` because they re-export the kernel and an
  adopter may install one of them holding no range on `@nielspeter/eess` at all — a break
  announced only where it happened would reach them as an inherited patch, under a
  changelog reading "Updated dependencies". Nothing in their own behaviour changes.

### Patch Changes

- Updated dependencies [22bd95d]
  - @nielspeter/eess@0.6.0

## 0.4.1

### Patch Changes

- bc38ee1: **Fix: a rule file may import a sibling module under `"type": "module"`.**

  TypeScript requires the emitted `.js` specifier for a relative import under
  `nodenext`, and Node performs no `.js` → `.ts` substitution — so the specifier
  `tsc` demands is the one Node cannot resolve. The failure was
  `ERR_MODULE_NOT_FOUND` rather than a `SyntaxError`, which the loader's fallback
  does not recognise, so the error rethrew:

  ```
  Error: rules.ts could not be loaded (Cannot find module '/…/sibling.js'
  imported from /…/rules.ts), so none of it could be diagnosed.
  ```

  `check`, `doctor` and `explain` all failed, and `explain` failed with a raw
  stack. In practice a TypeScript ESM project could use the CLI only while every
  rule fitted in one file with no local imports — the moment rules were split to
  share a `project()` instance, the CLI stopped working.

  The process loader now performs the substitution and the native import is
  retried. Resolution is the only thing that changed; execution is untouched, so
  a rule file still loads into the CLI's own module registry.

  Nothing to change in your rule files. If you split them, this is the release
  that lets the sibling line resolve: a relative `import { p } from './sibling.js'`
  in `arch.rules.ts`, alongside the package imports it already had.

  ```ts
  import { classes, project } from '@nielspeter/eess-ts'
  ```

  That relative specifier names a file in your tree, not an export of ours, so it
  is written here as prose rather than as a checked fence — this repo has no way
  to resolve it. The gap that makes that necessary is bug 0280.

  Two related repairs ship with it. `doctor` no longer suggests a test runner as
  the cause for a file that imports none — the sentence misled the reporter of
  this bug into concluding, in writing, that `doctor` refuses any file importing
  vitest. And `eess-mermaid`'s config loader carried the same shape and takes the
  same fix.

- 14137a6: **Correction: two names on the `@nielspeter/eess-ts` removal list are back.**

  The `0.5.0` entry in this changelog published a list of nineteen
  `@nielspeter/eess-ts` symbols removed from that package's barrel. Two of them —
  `isStrictFamily` and `resolveFlag` — were removed by mistake and are restored.
  The other seventeen are still gone.

  This package itself is unchanged; the bump exists so the correction reaches the
  readers the claim reached. A removal list published in a sibling's changelog has
  no other way to be corrected, because only the package that shipped the fix would
  otherwise bump — the reverse of the rule that makes a breaking change name its
  dependents.

  The full, current list of what left each barrel in `0.5.0`, and which symbols
  still resolve from `@nielspeter/eess/internal`, is in the
  [0.5 migration guide](https://github.com/NielsPeter/eess/blob/main/docs/migrating-to-0.5.md).

- Updated dependencies [bc38ee1]
  - @nielspeter/eess@0.5.1

## 0.4.0

### Minor Changes

- 48bf698: **Breaking (@nielspeter/eess):** an empty source can no longer be declared away, and it gets its own finding

  ADR-014 §4 states the precedence: "an empty source (`sourceEmpty`) outranks any declaration and names
  the source." The evidence gate honoured `declaredEmpty` before it ever read `sourceEmpty`, so a
  hand-assembled receipt could set both and pass. Measured before this change:

  ```js
  finishPreset(collectResult([], { examined: 0, sourceEmpty: true, declaredEmpty: true }))
  // -> green
  ```

  That is a verdict declaring away a source that loaded nothing — the escape hatch the comment beside
  that branch claimed this ADR had closed. It now reds, and so does the same receipt with `notRun`.

  **New finding id: `emitter/source-empty`.** An empty source previously produced the generic
  `emitter/pass-without-evidence`, whose remedy is "widen the selection, or declare it" — both wrong
  here, because no declaration can make an absent source into evidence. The new finding names the
  source and says so: fix the project, the tsconfig, or the glob. If you match on `ruleId`, this case
  moves from `emitter/pass-without-evidence` to `emitter/source-empty`.

  **The zero-examined message no longer names a preset's option.** It said `expectEmpty: true in a
preset's report options`, which ADR-014 §4 forbids at a seam that is frequently not a preset — the
  same defect that made `checkAll([])`'s remedy unreachable. It now names what a hand-assembled receipt
  can actually do: `collectResult(violations, { examined, declaredEmpty: true })`, or `.expectEmpty()`
  on a builder.

  **Every dialect is named at `minor` because every dialect ships this break.** They depend on the
  kernel, so an adopter installing one of them takes the new precedence without asking — and
  changesets propagates a dependency bump as a patch regardless, which is the release a `^0.x` range
  accepts silently (bug 0185's shape).

  **Both seams, not just one.** `mergeCollectResults` exempted a `sourceEmpty` member from its
  dead-member filter — correct for "did this member say why it contributed nothing", wrong once §4
  makes that answer a fault. Fixing only the gate left the two doors disagreeing about one receipt:
  `finishPreset` reddened it while `mergeCollectResults([thatMember, aHealthyOne])` stayed green. The
  merge names an empty-source member now.

  **`sourceEmpty` can now be contradicted, like every other flag that quiets a zero.** A source that
  loaded nothing cannot have yielded units to examine, so `{ examined: 900, sourceEmpty: true }` is
  `emitter/contradictory-evidence` — it used to be silent. `notRun` and `declaredEmpty` beside evidence
  already reddened; this was the one flag in the vocabulary with no falsifier.

  **The contradiction names the flag it contradicts.** `emitter/contradictory-evidence` hardcoded
  `notRun` in its message, so a contradicted `sourceEmpty` told you to "drop the notRun flag" — one you
  never set. It names the actual flag now, with the matching remedy.

  **Not affected:** every builder-produced verdict. A terminal that loaded nothing already carried its
  own source finding and exits before this gate. The population this changes is the hand-assembled
  receipt, which is what ADR-014's gate exists for.

- 725281f: **Breaking** — the published barrels stop re-exporting 37 internal helpers.

  These were on the entry point but were never API: nothing outside their own
  package's `src/` referenced them, no `docs/` page or README taught them, and every
  test that used one reached past the barrel into the source module already. Measured
  before the change: 253 of 664 exported symbols appeared in no documentation at all,
  and these 37 were the subset that no reader could have found and no consumer could
  have learned to use.

  `eess-mermaid` loses the free predicate/condition functions — `haveNameMatching`,
  `areAbstract`, `notDependOnStereotype` and the rest of that block. The documented
  surface is the fluent builder that wraps every one of them
  (`classes(d).that().areAbstract()`), per ADR-003; the free functions were the
  plumbing behind it. Names like `haveNameMatching` looked documented only because
  `docs/classes.md` and `docs/api-reference.md` are the **TypeScript** dialect's pages
  and the names collide.

  `eess-ts` loses glob-evaluator, disk-set, project-registration and diagnosis
  internals. `eess-md` loses nothing (`presentExternalRoots` was removed and then
  restored — see below).

  Kept deliberately, because "unreferenced in this repo" is not the same as
  "accidental" for a library: `taskItems()` and `TaskItemRuleBuilder` are a builder
  entry point exactly like `docs()` and `links()`, `RowMatchOptions` is a **required**
  argument to `rows()`, and `parseClassDiagram` throws the already-documented
  `MermaidUnitParseError`. Seven more went back on the barrel because removing them
  turned them from undocumented API into dead code, which is a different decision than
  this one — they stay visible as undocumented surface in `check:docs-code` rather
  than being quietly deleted.

  `eess-crossvalidate` is named here because it peer-depends on all three dialects.
  It imports none of the removed symbols and needs no change — but a consumer reading
  its changelog should see the break named, not "Updated dependencies" (bug 0185).

  ## Removed with no replacement — the full list

  These 37 are dialect-local. They were never kernel symbols, so
  `@nielspeter/eess/internal` does **not** have them and no import path reaches them any
  more. If you used one, the fluent builder is the supported route.

  **`@nielspeter/eess-ts` (19)** — FAULT_ADVICE, ON_DISK_ADVICE, buildDiskSet, collectCalls, collectObjectLiteralFunctions, diagnoseGlob, emptyProjectAdvice, fromObjectLiteralFunction, globSitesOf, isDeadGlobTree, isDeadSite, isStrictFamily, isTypeOnlyReExport, loadedNothing, registerProjectRoots, registerRootCompilerOptions, resolveFlag, splitGlobArgs, verbatimModuleSyntaxFor

  **`@nielspeter/eess-mermaid` (18)** — areAbstract, conditionHaveStereotype, dependOn, extendClass, extendName, haveAtLeastOneMethod, haveMemberNamed, haveMethodNamed, haveNameEndingWith, haveNameMatching, haveNameStartingWith, haveNoMembers, notDependOn, notDependOnStereotype, notExist, notExtendStereotype, notHaveStereotype, predicateHaveStereotype

  The mermaid list is the free predicate/condition block in full. Every one is available
  as a builder method (`classes(d).that().areAbstract()`, `.should().notHaveStereotype(x)`)
  — that is the documented surface per ADR-003, and it is unchanged.

  Two eess-ts entries are worth calling out because their siblings survived:
  `collectCalls` went while `fromCallExpression` from the same module stayed, and
  `fromObjectLiteralFunction` went while `fromFunctionDeclaration` and
  `fromMethodDeclaration` stayed. In both cases the survivor is reachable from a
  documented path and the removed one was not.

- 725281f: **Breaking** — the kernel splits into two entry points. Family plumbing moves from
  `@nielspeter/eess` to `@nielspeter/eess/internal` (ADR-011).

  `@nielspeter/eess` had never declared what its public API was. It was implied — the
  union of whatever the five dialects happened to import — so nothing could check the
  boundary, and 78 engine internals sat on the published surface: `shallowClone`,
  `isRecord`, `resetEdgeCoverage`, the glob-tree vocabulary, the suppression and
  edge-coverage counters. Because `check:family` required each dialect to re-export
  every kernel symbol its own source imports, each of those was published again by
  every dialect that touched it.

  **What moved.** 71 symbols now live at `@nielspeter/eess/internal`. If you import one
  from `@nielspeter/eess`, change the specifier — nothing was deleted or renamed.

  If you consume a DIALECT and hit one of these, note that `@nielspeter/eess/internal`
  resolves for you only if the kernel is hoisted to your `node_modules` root. Under
  pnpm's isolated layout or Yarn PnP it will not: add `@nielspeter/eess` to your own
  dependencies. That is a direct dependency the family otherwise does not ask of you,
  and it is the honest cost of reaching plumbing.

  **What did not move**, because "unreferenced in this repo" is not "not API":
  `correspondence` and `CorrespondenceBuilder` (documented on six pages, and the public
  surface of eess-md and eess-crossvalidate), `reportViolations` and `finishPreset`
  (named seams in ADR-008), and the `ArchJson*` types, which describe the `--format
json` output that `docs/agent-integration.md` teaches.

  Also still on the root, and worth naming because an earlier draft of this changeset
  said otherwise: `globNode` and `globAnyOf` (the constructors a user-written
  `definePredicate` needs to declare its globs — a documented extension point), and
  `CorrespondenceOptions`, `RelationSpec` and `KeyBy` (the parameter types of
  `correspondence()` and `preserveRelations()`, both public). **Do not rewrite imports
  of those five to `/internal`** — they are not there.

  **The dialects' surfaces shrink too.** A dialect no longer re-exports kernel plumbing
  it only uses internally, so `eess-ts`, `eess-md` and `eess-mermaid` each drop what they
  used to forward. For those, the rule above applies — the symbol is a KERNEL symbol and
  `@nielspeter/eess/internal` has it.

  **That rule does not cover the 37 dialect-local symbols removed in the same release.**
  Those were never kernel symbols, so `/internal` does not have them and there is no
  replacement path; see the companion changeset for the list and the reasoning.

  Measured at release: the kernel root goes 156 → 86 exports, with 673 scanned across
  the family's published entry points. All 86 root exports are documented; 116
  dialect-side exports are still undocumented and are reported rather than gated — ADR-011 clause 1
  covers the kernel root, and no ruling covers the dialects yet (bug 0220).

  `@nielspeter/eess/internal` is a published, versioned contract — breaking it still
  needs a changeset. What it is not is API: nothing there is taught by `docs/` or a
  README, and a consumer writing rules never names it. That boundary is enforced inside
  this repo and is convention outside it, which ADR-011's Enforcement table records as
  `manual` rather than claiming otherwise.

  **Also in this release, and narrower than it sounds:** `@nielspeter/eess-crossvalidate`
  raises its peer floors on the four dialects from `>=0.1.1` to the versions current at
  release. `>=0.1.1` admitted any dialect ever published, which since the kernel split can
  resolve **two copies of `@nielspeter/eess`** — and the kernel holds module-level state
  (coverage counters, suppression counters, identity collisions, the cache registry), so
  that state splits silently. If you pin an older dialect alongside crossvalidate you will
  now get an `ERESOLVE` instead, which is the point.

- 17f8d45: **Breaking (@nielspeter/eess-mermaid):** `eess-mermaid check` now fails on a rule file that enforces nothing

  ADR-014 requires every emitter to refuse a verdict it has no evidence for. This dialect's `check`
  command called `builder.check()` and counted the throws, which never looks at what a rule examined.
  Measured before this change, against the built binary:

  | rule file                                   | before                                                           |
  | ------------------------------------------- | ---------------------------------------------------------------- |
  | `export default [{ check: () => {} }]`      | `✓ eess-mermaid — 1 rule across 1 file · 0 failing`, **exit 0**  |
  | `export default [{ violations: () => [] }]` | `✓ eess-mermaid — 0 rules across 1 file · 0 failing`, **exit 0** |
  | `export default []`                         | `✓ eess-mermaid — 0 rules across 1 file · 0 failing`, **exit 0** |

  **The receipt was already there.** Every builder in this dialect extends the kernel's
  `TerminalBuilder`, whose `violations()` has returned a `CollectResult` since ADR-014 — a real rule
  with a dead selector already reddened. What was missing was that the CLI never asked for it, and
  that its loader keyed on `check`, which any hand-rolled object satisfies.

  **What changed.** The loader requires `violations()`; the command loads per rule file, consults the
  evidence gate, and names the rule file a finding came from; and a rule file that contributes no rules
  reds with its own finding instead of ticking over a zero denominator.

  **New on the package root:** `collectResult`, `finishPreset`, `reportViolations` and the
  `CollectResult` type, re-exported from the kernel. They are the migration path for the break above —
  `import { collectResult } from '@nielspeter/eess-mermaid'`, no second install — and the dialect's own
  CLI now uses them, which `check:family` requires it to re-export.

  **A non-builder in the array is now a loud error, not a silent skip.** A rule file holding a real
  builder beside a hand-rolled object used to run the hand-rolled one; now the file is refused, naming
  the offending entry by index (`cli/rule-file-misconfigured`). This matches `eess-ts`, and it exists
  because the alternative was worse: dropping the entry silently turned a rule that ran and threw into
  a green run under a denominator that still counted it.

  **One JSON field changes.** `summary.reason` is now `null` where it previously carried the failing
  rule's `because`. The per-violation `because` field is unaffected and carries the same text, so
  nothing is lost — but a consumer reading `summary.reason` should read `violations[].because` instead.

  **What breaks.** A rule file exporting a hand-rolled object with only a `check` method — or exporting
  nothing — used to pass and now fails. That is the point: it was certifying nothing. **What to do:**
  export the builders you meant to check. A builder produced by this package's fluent API already
  carries its receipt and is unaffected; this repository's own `mermaid.rules.ts` passes unchanged.

- 4fa5e84: **Breaking (@nielspeter/eess):** every builder's `violations()` returns a
  receipt, and the emitters take one.

  [ADR-014](https://github.com/nielspeter/eess/blob/main/adr/014-the-emitter-refuses-a-verdict-without-evidence.md):
  evidence is required at every seam where a verdict leaves eess, not only at the
  terminal. `CollectResult` is now an `ArchViolation[]` carrying `examined`,
  `sourceEmpty` and `declaredEmpty` as own properties. `finishPreset`,
  `reportViolations` and `throwIfViolations` accept and return it.

  **Why this break exists.** A consuming project shipped four corpus gates as
  hand-rolled loops, importing eess's types and its printer and never a
  `RuleBuilder`. Three went inert in one week — a `continue` on a malformed row, a
  counter that fell from 38 compared against 0, a header count compared against
  nothing. Each printed green. The agent that wrote them had been told to use eess
  properly and had a working rule file in the same directory, so neither
  documentation nor example reached it. The seam had to refuse.

  **What breaks for you.**
  - `.violations()` returns `CollectResult`, not `ArchViolation[]`. It is still an
    array — `.length`, iteration, `map`, `filter` and `for…of` are unchanged — so
    most call sites keep compiling. Across this whole workspace the retype produced
    **15 type errors**, which is the measured size of the migration.
  - **`expect(x.violations()).toEqual([])` now fails.** A deep-equal against a bare
    `[]` compares the receipt's own properties too. Use `toHaveLength(0)`, or
    `expect(v.map((x) => x.ruleId)).toEqual([])` to keep asserting identity.
  - A custom builder's `collectViolations()` must return `collectResult(violations,
{ examined })` instead of an object literal. You get one compile error naming
    the member.
  - Handing an emitter a bare array is now a type error, and at runtime a
    configuration finding — `emitter/no-receipt`.

  **Three new unsuppressable rule ids**, the kernel's first hardcoded ones:
  `emitter/no-receipt` (no evidence at all), `emitter/pass-without-evidence` (zero
  examined, zero violations, no declaration) and `emitter/expired-declaration`
  (declared empty, then examined something).

  **A preset that examines nothing now says so**, which is the point and the part
  most likely to redden an existing build. If your corpus legitimately has none of
  a preset's subject — no ER diagrams, no exemptions — declare it with
  `expectEmpty: true`, now on `PresetReportOptions` and therefore on every preset
  in the family. The declaration **expires**: the day the subject appears, it reds
  with `emitter/expired-declaration`. That expiry is what makes it a declaration
  rather than a mute button, and it is why `overrides: { id: 'off' }` is not
  accepted as one — an instruction eess would have to read intent into, and a claim
  nothing can contradict.

  `--format json`'s `summary` gains `examined` (`null` when the caller supplied no
  evidence), because `JSON.stringify` drops an array's own properties.

  The five dialects are named because the break is the kernel's and their
  changelogs should say what changed rather than "Updated dependencies"
  (bug 0185). The four with a barrel — `eess-ts`, `eess-mermaid`, `eess-md` and
  `eess-gherkin` — also re-export the receipt seam, so a standalone consumer of one
  of them never needs a second kernel install to build, merge, report or finish
  one. `eess-crossvalidate` is the exception: it ships flat entry files rather than
  a barrel, and each carries only what its own bindings use, so reaching the
  constructors from there may still need the kernel directly.

- 4fa5e84: **Breaking (@nielspeter/eess):** `presetConstructsNothingViolation` is removed
  from `@nielspeter/eess/internal`.

  It had **no call site anywhere**: not in any of the five dialects, not in this
  repo's scripts, not in a test. Measured before removal — the only occurrence of
  `presetConstructsNothingViolation(` in the workspace was its own definition. It
  was a constructor for a finding nothing constructed, which is
  [bug 0190](https://github.com/nielspeter/eess/blob/main/work/bugs/fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md):
  an id with no producer reads as coverage while certifying nothing.

  **Deleted rather than wired**, and that is the decision worth naming. The obvious
  fix was to give it a caller. It was rejected because the finding it produces
  names `(presetName, optionsHint)` — dialect vocabulary the kernel emitter cannot
  know — and because
  [ADR-014](https://github.com/nielspeter/eess/blob/main/adr/014-the-emitter-refuses-a-verdict-without-evidence.md)
  makes the emitter refuse an evidence-free verdict directly, which reaches every
  hand-assembler rather than only the presets someone remembered to guard. A
  finding with an id and no producer is bug 0190's shape with a label on it.

  The preset-shaped diagnosis it was meant to carry already exists dialect-side and
  is unchanged: `eess-ts`'s `assertEnabled` builds it with its own `ruleId`,
  `bypassFilters` and remedy.

  **Nothing that ran before stops running.** `dispatchRule`, `validateOverrides`,
  `throwIfViolations` and `finishPreset` are untouched, and the `'off'` /
  `'warn'` / `bypassFilters` precedence in `dispatchRule` is unchanged — the test
  pinning it still passes.

  The five dialects are named because they depend on the kernel and this is a
  removed export, so their changelogs should say what changed rather than
  "Updated dependencies" (bug 0185). None of them imported it; none needs a source
  change.

  **New (@nielspeter/eess, @nielspeter/eess-ts):** `EMITTER_CONTRADICTORY_EVIDENCE`
  (`emitter/contradictory-evidence`) joins the three emitter rule ids on both roots.

  It fires when a receipt marked `notRun: true` carries a non-zero `examined` or a
  violation — a rule that never ran can have neither. `notRun` is the flag that
  exempts a member from `mergeCollectResults`'s dead-member filter, so without this
  it was the one thing in the evidence vocabulary that could quiet a zero and could
  not be contradicted. `declaredEmpty` always had its expiry; this is the same
  property for the third state.

  Additive: nothing that was green goes red unless it was already claiming both
  that a rule did not run and that it examined something.

- 99a00d4: **Breaking (@nielspeter/eess, @nielspeter/eess-ts): `throwIfViolations` is removed from the public surface.**

  It is gone from three barrels: the kernel root (`@nielspeter/eess`), the
  `eess-ts` root, and the `@nielspeter/eess-ts/presets` subpath.

  **What to do instead.** The call was a one-line alias for `finishPreset` in its
  default mode, and always had been. Replace

  ```ts
  throwIfViolations(violations)
  ```

  with

  ```ts
  import { finishPreset } from '@nielspeter/eess-ts/presets'

  finishPreset(violations, { report: 'throw' })
  ```

  It is on all three barrels, so the import line does not move wherever you took
  the old one from:

  ```ts
  import { finishPreset } from '@nielspeter/eess'
  import { finishPreset as fromTsRoot } from '@nielspeter/eess-ts'
  import { finishPreset as fromPresets } from '@nielspeter/eess-ts/presets'
  ```

  Behaviour is identical — emit to stderr, then throw one aggregated
  `ArchRuleError`. Taking the option explicitly is the point: you can choose
  `report: 'return'` or `'warn'` at the same seam, which the alias hid.

  On `@nielspeter/eess-ts/presets` that became true in this release: the alias was
  published on that subpath and its replacement never was, so `finishPreset` is
  added there now. If you import from `/presets`, you need this version or later
  for the migration to resolve.

  **Why an alias was worth removing.** Not because it was unsafe — your current
  call is type-correct and always has been. It goes because it was a second name
  for one door, and the name hard-coded a choice that belongs to you: whether a
  preset throws, returns its violations, or warns. `finishPreset` makes that an
  argument you pass rather than a decision baked into which function you call.

  The four dialects take a **minor**, not a patch. They do not use the symbol, but
  they depend on the kernel, so this break reaches an adopter through whichever
  dialect they installed. A patch would not be enough: changesets propagates an
  inherited bump as a patch whatever the config says, and a patch is the release
  your caret range takes without asking, under a changelog reading "Updated
  dependencies". Naming them at minor is the only way you get told.

### Patch Changes

- 725281f: Every package removes `dist/` before it builds.

  `tsc -p` overwrites; it never deletes. A source file that is deleted or moved left
  its `.js` and `.d.ts` behind forever, and `dist/` is gitignored, so nothing showed
  it. Measured before the fix: **36 orphaned `.d.ts`** across the workspace — 34 in
  `eess-ts` — the oldest from plan 0165's engine copy, whose `src/` counterparts no
  longer exist.

  That is shipped output, not a local artifact: `dist/` is what a consumer installs.
  It also silently corrupts any measurement that reads the emitted types — a survey
  of the dialects' public type surface was run against `dist/` during this work and
  answered from files whose source had been deleted.

  `check:integrity` now requires every package that builds to clean first. It checks
  the mechanism rather than scanning for stale files: after this change there are
  never any, and a check that cannot fail is worth less than no check (ADR-009). What
  can still regress is a package added later with no `prebuild`, and that is what it
  catches.

- Updated dependencies [48bf698]
- Updated dependencies [3a68b5c]
- Updated dependencies [8934365]
- Updated dependencies [725281f]
- Updated dependencies [abc5957]
- Updated dependencies [e82c27d]
- Updated dependencies [95bedfb]
- Updated dependencies [725281f]
- Updated dependencies [725281f]
- Updated dependencies [d4e586c]
- Updated dependencies [3c58845]
- Updated dependencies [39517a3]
- Updated dependencies [4fa5e84]
- Updated dependencies [4fa5e84]
- Updated dependencies [99a00d4]
  - @nielspeter/eess@0.5.0

## 0.3.0

> **Upgrading from 0.1.3? Read the 0.2.0 section below as well.**
> 0.2.0 was versioned but **never published to npm** — the last release
> of this package was 0.1.3, so this release carries two minors' worth of
> changes. A `## 0.2.0` heading normally means "a version you already
> have"; here it does not, and some of the changes that will affect your
> build are in it.

### Minor Changes

- 7031427: A rule that selects subjects and asserts nothing about them now fails — bug 0155.

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):** a rule
  written as `.that().<predicate>.should()` with no condition after it used to
  pass in **total silence**. It now produces an unsuppressable configuration
  finding, so a build that was green on such a rule will go red on upgrade with
  no code change of its own.

  That is the fix working. Such a rule cannot fail, so it certifies nothing while
  reading as coverage — the false-green class ADR-009 and ADR-010 exist to make
  unrepresentable.
  - **The guard was unreachable, not merely quiet.** It tested
    `_conditions.length === 0 && _phase === 'predicate'`, and `should()` sets the
    phase to `'condition'` — so for every rule shape the DSL documents it could
    never fire. Even the stderr warning it was routed to never appeared. The
    `_phase` term is gone.
  - **A finding, not a warning**, per ADR-009 rule 1's discriminator: the remedy
    is not optional. There is no state in which "keeps asserting nothing" is
    correct — add a condition, or delete the rule. (`no-silent-catch` and
    `no-empty-bodies` stay `warn` precisely because they carry suppressible false
    positives a reader must judge one by one. This carries none.)
  - **`bypassFilters`**: `error` regardless of `.asSeverity('warn')`, refused by
    `.excluding()`, skipped by diff and baseline. It reports that the rule's own
    instrument is broken, not a fault in what was examined.
  - **A dead selector still reports as a dead selector.** This finding fires only
    when subjects were actually selected; a rule with a dead glob and no
    condition reports the dead glob, the more useful root cause.
  - **Every builder gives the same answer.** `slices()`, `schema()`,
    `schemaFromSDL()` and `resolvers()` carried the identical branch as a stderr
    warning and now fail too, each with its own remedy. Fixing only the kernel
    would have left one DSL with four different answers to the same mistake.

  **Every dialect is named deliberately.** The behaviour change is in the kernel,
  but an adopter installs `eess-ts` (or `-md`, `-mermaid`, …) and reads _that_
  package's changelog. Declaring only the kernel would route this text to a
  package they may not know exists, while their own changelog said "Updated
  dependencies" — the standalone-sufficiency failure `check:family` exists to
  prevent, in documentation rather than code.

  **Migration:** each finding names the rule and both remedies. Add the condition
  you meant to assert, or delete the rule. If a rule was deliberately held as a
  reusable _selection_, keep holding it — the finding fires only when a rule is
  actually executed, not when a selection is derived from.

  Measured before landing: **zero** assertion-less rules across this repo's own
  five gate files, and one affected test — a kernel contract test that was green
  for the wrong reason and is rewritten here to prove its contract directly.

- 5c4a3ec: New kernel re-exports closing real standalone-sufficiency gaps — plan 0089 Phase 1.

  **Fixed (0.x — minor signals the addition, not a 1.0 stability claim):** each
  sibling dialect promises to be a complete tool on its own — a user installing
  only one package gets everything they need, with no second, direct
  `@nielspeter/eess` install. A new `family.rules.ts` dogfood gate
  (`check:family`) now asserts this mechanically, and running it against the
  real repo for the first time surfaced genuine gaps in every dialect:
  - **`@nielspeter/eess-mermaid`** was missing `marksAssertsCardinality` — the
    one kernel symbol `conditions/class.ts` used internally that its own
    `core/index.ts` barrel didn't carry.
  - **`@nielspeter/eess-gherkin`** had **zero** kernel re-exports before this
    fix, despite its own `builder.ts` importing `RuleBuilder`, `Condition`,
    `Predicate`, and `ArchViolation` directly. All four are now re-exported.
  - **`@nielspeter/eess-crossvalidate`** — the family's binding tool, and the
    one dialect with no allowlist exception — had none of its 7 flat entry
    files (`mermaid-ts`, `md-ts`, `md-mermaid`, `files`, `md-gherkin`,
    `gherkin-ts`, `md-mermaid-er`) re-exporting the kernel symbols each one
    imports (`correspondence`, `finishPreset`, `ArchViolation`, `Direction`,
    `Selection`, `ElementInfo`, `PresetReportOptions`). Each subpath now
    re-exports exactly what it itself imports.
  - **`@nielspeter/eess-md`** had **zero** kernel re-exports before this fix,
    despite `rules/ledger.ts`/`rules/adr.ts` using `RuleBuilder`, `Predicate`,
    `Condition`, `ConditionContext`, `ArchFix`, `PresetReportOptions`,
    `PresetBaseOptions`, `finishPreset`, `generateCodeFrame`, `not`,
    `dispatchRule`, `validateOverrides` internally. All now re-exported. Also:
    `correspondence`/`CorrespondenceBuilder` — required by this package's own
    README example (`rows()` + `correspondence()`, the flagship way to bind a
    markdown table to code) but never actually re-exported, so that documented
    example did not compile against `@nielspeter/eess-md` alone; found in
    review, fixed the same way.
  - **`@nielspeter/eess-ts`** gained its whole preset-authoring toolkit
    (`reportViolations`, `dispatchRule`, `validateOverrides`,
    `throwIfViolations`, `finishPreset`, `presetConstructsNothingViolation`,
    `RuleSeverity`, `PresetBaseOptions`, `PresetReportOptions`, `ReportMode`,
    `ReportOptions`) at the package root — a convenience, not a gap fix: these
    were already reachable via the `/presets` subpath, and 0088 already
    ratified "root or presets" as satisfying standalone sufficiency for this
    package. No second install was ever required here.

  **Migration:** none needed — every change here is a new, additive re-export.
  Nothing that worked before stops working.

- 7031427: **Breaking (@nielspeter/eess)** — a second `.should()` no longer discards the
  first assertion (bug 0156, the kernel half). 0.x, so a minor signals it.

  The kernel's `RuleBuilder.fork()` cleared the condition list, so
  `.should().X().should().Y()` silently dropped `X`. A rule that asserted two
  things asserted one, and nothing reported the loss — a false green in the
  engine itself.

  **Read this if you write rules with `eess-md`, `eess-mermaid` or
  `eess-gherkin`.** All three extend the kernel's `RuleBuilder`, so all three
  carried this. On upgrade, a rule spelled with two `.should()` calls starts
  enforcing the assertion it was silently dropping, and **can report violations it
  never reported before**. Those findings were always real; they were being
  discarded. Check each one on its merits rather than re-baselining.

  The dialects are named at `minor` rather than inheriting a `patch` because the
  change is observable in their output (bug 0185).

  **`eess-ts` is named too, and it is the one dialect this does not actually
  change.** It carries its own copy of the builder stack, already fixed, so its
  behaviour is identical before and after. `check:release` required it anyway and
  is right to: the rule reads the dependency graph, and eess-ts really does depend
  on `@nielspeter/eess`, so an adopter of eess-ts would otherwise inherit this
  release as a silent patch. That the declaration over-states what changes _for
  that one package_ is a consequence of the duplication, not of the rule — the
  gate cannot know a dialect quietly stopped using the kernel module it depends
  on. Recorded rather than waived.

  **Why it was one-sided.** `eess-ts` got this fix when plan 0165 copied the
  upstream engine in; the kernel did not, and nothing recorded the split. The
  duplication that allows it is [plan 0188](https://github.com/nielspeter/eess/blob/main/work/plans/0188-unify-the-duplicated-engine-modules.md).

### Patch Changes

- Updated dependencies [7031427]
- Updated dependencies [7031427]
- Updated dependencies [26f7352]
- Updated dependencies [7031427]
  - @nielspeter/eess@0.4.0

## 0.2.0

### Minor Changes

- 928ce4a: Fold ts-archunit's fail-closed engine into the kernel (plan 0088), porting
  its ADR-008/ADR-009 doctrine as eess ADR-009 (Agent-First Failure Surfaces)
  and ADR-010 (A Pass Is Constructed From Evidence).

  **Breaking (0.x — minor signals it, not a 1.0 stability claim):**
  - **A rule that examines zero units now throws by default.** Previously,
    many rule shapes silently passed when a predicate matched nothing, a
    glob resolved to no files, or a project loaded no source at all —
    indistinguishable from "correctly found nothing wrong." That's now an
    unsuppressable configuration finding (`bypassFilters: true` on the
    violation) unless declared intentional with the new `.expectEmpty()`
    chain method. `.excluding()` and inline exclusion comments cannot
    silence it; ordinary `.check({ baseline })`/`.check({ diff })` filtering
    doesn't either.
    **Migration:** if a rule you own legitimately expects an empty corpus
    right now (mid-migration, a folder not yet populated), add
    `.expectEmpty()` to the chain. Everything else needs no change — the
    new throw only fires where the rule's own instrument was already silently
    broken.
  - **A held selection is no longer mutated by chain methods.**
    `.that()`/`.excluding()`/`.rule()`/`.because()`/`.expectEmpty()` (and
    `RuleBuilder`'s `.addPredicate()`/`.addCondition()`) now return an
    independent copy instead of mutating `this` — a real bug fix (a second
    rule built from a held selection could previously inherit the first
    rule's narrowing/exclusions/id silently). Code that relied on the old
    in-place mutation (holding a builder variable across multiple mutating
    calls and expecting each call's effect to be visible through the
    original reference) will behave differently — correctly. No known
    consumer code does this; it's named here in case any does.
  - **`eess-ts`'s `layeredArchitecture()` preset's `restrictedPackages`
    option now correctly enforces.** It silently under-enforced before (a
    discarded accumulator only worked by accident under the old mutation
    semantics) — an existing ruleset using this option may see new,
    correct violations it was never actually checking for.

  **Unchanged:** predicate/condition semantics and names, rule syntax,
  `// eess-ts:disable` comment syntax, `arch-baseline.json`'s format,
  `ruleId`/`because`/`Fix:`/`Docs:` violation fields, the existing
  `eess-ts` test suite (1961 tests) — only ~13 of which needed updating,
  each because it asserted the old silent-pass as if it were a feature,
  not because any rule-authoring API changed.

  **New, exported from both `@nielspeter/eess` and `@nielspeter/eess-ts`:**
  `CollectResult`, `.expectEmpty()`/`.expectNonEmpty()` (the latter is the
  sharper opposite — it overrides a `.notExist()`-shaped condition's own
  cardinality exemption, reddening if the corpus you declared "must have
  subjects" doesn't), `marksAssertsCardinality`/`assertsCardinality` (the
  extension point for a custom `defineCondition()` to gain the same
  exemption `.notExist()` has), `Matcher`, `BaselineFilter`/`DiffFilterLike`.
  `reportViolations`/`finishPreset` are now also reachable from
  `@nielspeter/eess-ts/presets` for a standalone consumer building a custom
  preset.

  `@nielspeter/eess-md`, `-mermaid`, `-gherkin`, `-crossvalidate` ship no
  source changes of their own in this release — the minor bump tracks the
  kernel's dependency range (their `RuleBuilder<T, P>`/`correspondence()`
  usage inherits the new evidence gate for free) and, per plan 0088's own
  "family boundary" note, is a live capability the moment a consumer
  upgrades: an existing rule in any of these dialects that silently passed
  on an empty corpus will now throw too, not staged behind a later opt-in.

### Patch Changes

- Updated dependencies [928ce4a]
  - @nielspeter/eess@0.3.0

## 0.1.3

### Patch Changes

- 286c1d5: Correct the README: cross-validating a diagram against TypeScript code **ships
  today**, and the page said it was still planned.

  The line described binding a diagram to its implementation — "so either side
  drifting fails the build" — and then pointed at plan 0059 as though the work were
  ahead of us. It is behind us. That capability is
  `diagramMatchesCode()` in `@nielspeter/eess-crossvalidate`, and it has been
  gating this repo's own kernel diagram for several releases. The plan link is kept,
  now labelled as design history rather than as a roadmap entry.

  No code changed. This is a documentation patch, and it ships because `README.md`
  is in this package's `files` — the stale sentence is what npm renders on the
  package page, so a reader evaluating eess-mermaid was being told the headline
  reason to adopt it did not exist yet.

  Worth stating plainly, because it is the defect class this project exists to
  catch: a shipped capability documented as unbuilt reads exactly like a missing
  feature, and nothing in the gate chain notices. Two records filed the same day
  are the same shape — a proposal cataloguing a future "GraphQL dialect" that has
  shipped in `@nielspeter/eess-ts/graphql` since before the catalog was written,
  and a corpus-listing primitive proposed for md/gherkin that is already public API
  in both. Prose about what exists is drift like any other; it simply has no rule
  watching it yet.

- Updated dependencies [0385ecb]
  - @nielspeter/eess@0.2.2

## 0.1.2

### Patch Changes

- Updated dependencies [2f219de]
  - @nielspeter/eess@0.2.0

## 0.1.1

### Patch Changes

- Verify the tokenless release pipeline (OIDC trusted publishing + provenance) end-to-end. No API changes.
- Updated dependencies
  - @nielspeter/eess@0.1.1
