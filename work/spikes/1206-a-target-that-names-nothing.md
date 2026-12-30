# [Spike 1206](./1206-a-target-that-names-nothing.md): a target that names nothing

**Amended 2026-12-30, after an independent review of this spike.** The core stands: a ban that never worked is found, the author's declaration is the answer to a right one, and what a preset writes by itself is not asked. The review ran the text on the released versions, and seven things changed. What follows below is the spike as it was;
**where the two differ, this list and [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) are right**, and section 6 is replaced by the ADR's own text. The work is [plan 1248](../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md), for a 1.x, and [plan 1249](../plans/1249-a-dead-target-is-a-finding.md), for a `major`.

| the spike said                                                                                                | what the review found                                                                                                                                                                                                                                                                              | what is decided                                                                                                                                                                                         |
| ------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| one ground for every glob, "whether the glob forbids, narrows, allows, leaves out or gives a layer its files" | with `src/data` on disk and outside the tsconfig, `doctor` names the blind layer today, and that text would have called it there. A selection over `src/none/**` with `.expectEmpty()` is red today, and `expectMissing` would have lowered it                                                     | three grounds. What is forbidden is asked of the project, its imports, the disk and the installed packages; a layer of what the project reads; a selection stays as it is, and no declaration lowers it |
| nothing of what lowers the dead finding itself                                                                | `eess-ts baseline` on the day of the upgrade would park the dead ban for good                                                                                                                                                                                                                      | nothing lowers it. The declaration is the one way out                                                                                                                                                   |
| "each run lists it", with the near name, and that is the safeguard against a slip                             | `.check()` prints nothing of a declared slip, in Python or in TypeScript, and eess-ts's JSON has no place for it. Whoever writes the ban and the declaration in one go never sees a red, and the trial of pull request 534 met a line of that kind that was said at every run since August, unread | a declared target with a near name is an error until the declaration answers it: `.expectMissing('src/v1/**', { not: 'src/v2' })`. The line stays, and nothing rests on it                              |
| "an exclusion that would except everything is a finding"; "disclosed, not refused"                            | the review of [spike 0386](./0386-strings-that-name-code.md) had refuted both                                                                                                                                                                                                                      | cut. What is left out and what is allowed is `pending`, for eess-ts and eess-py alone, and not in 2.0                                                                                                   |
| the generated folder, by its rare layout                                                                      | with a plain `"include": ["src"]` no spelling is green on both machines. Nor is one fixed declaration for a rule function that runs over several trees                                                                                                                                             | both are named as limits, with what to do, and so is a slip in the first folder, which reads as a package's name                                                                                        |
| alternatives in braces count as one                                                                           | `'src/{infra,infar}/**'` is quiet where the same two as a list are red: the shortest way from red to green, with no line in any output. Two of the 175 globs have braces                                                                                                                           | each half is asked, but for a file's ending. It closes [bug 1241](../bugs/fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md) for what is forbidden                                        |
| a walk that gives up is a finding                                                                             | today's walk also answers "not determined" where a glob's text merely holds the name of a folder it leaves out (`src/routse/**` beside a folder `out`), which for a ban would be a pass                                                                                                            | "not determined" is a finding, never "there", and that reading by the text does not go into the new ground                                                                                              |

**What the spike did not cite, and is the best evidence for it:** eess-md has shipped the twin since 0.15. `corpus({ roots, expectEmptyRoots })` names one glob, is refused beside living ones, and expires.

**Added while the plans were written:** the error for a near name cannot reach eess-py's dotted names in a 1.x. `.expect_missing("app.v1")` beside `app.v2` is right and green today, so that half is in [plan 1249](../plans/1249-a-dead-target-is-a-finding.md).

Run 2026-12-30, time-boxed to 90 minutes, on `a-target-that-names-nothing`, cut from `eess-py-next` at fe72a7f7f. No change to the engine or a package: it brings a
design back for a decision. Measured on the released eess-ts 1.3.0, eess 1.2.0, eess-binding 1.4.0 and eess-py 1.1.2.

**The question.** eess-ts says nothing of a forbidden folder that matches nothing, nor of one empty layer among live ones. ts-archunit, from which eess-ts came, gave up both guards, the first when it was planned and the second after it was built: a misspelling and a rule made in advance
are the same text, and an author had no way to say which it was. eess-py asks the author to say it
(`.expect_missing(…)`). Does one declaration that takes a glob and a layer as well as a name make both guards right in eess-ts, and what does it cost?

**Answer: yes, and it belongs in 2.0.** Three conditions make it right, each measured below. A target is dead only where neither the project, the disk nor the installed
packages have it. It has expired only by what the project reads, never by the disk. And what a preset writes by itself is never asked. The cost in four real
projects is seven places to edit: one mend, one declaration and five deletions. The declaration itself can come first, in a 1.x, so that a project is green on the day it takes 2.0.

**What speaks most against it:** of 175 globs in four real projects the guard finds **one** mistake, and that one has no near name on disk. The finding would have offered the
declaration, and an agent that took it would be green again over the same broken ban. The declaration makes the silence a sentence that somebody can read. It does
not make it true.

## What is there already

- **ts-archunit** [measured the fault](https://github.com/nielspeter/ts-archunit/blob/main/plans/0072-a-denylist-glob-that-cannot-match.md) and refuted two ways to find it without the author (ts-archunit's plan 0072): "the information needed is not in the
  code. It is in the author's head." Its answer was a word that the author adds to say that a ban **is** live, `.expectGlobsMatch()`. It was marked ready and never built, and its own record says why it helps little: who mistypes a glob
  has seldom remembered the word. It refused the opposite, a way out, since that is "one word, silent forever, typo or not, and nothing revisits it".
- **eess-py's declaration answers that.** It is no silencer. It names one thing, it is refused where the rule does not name that thing, it fails when the thing comes, and every run
  lists it ([spike 1048](./1048-how-a-declaration-that-an-import-is-missing-is-judged.md)). eess-ts has the same shape in `.expectEmpty()`.
- **`expect_missing()` takes dotted names only.** `not_import(files("app/old/**")).expect_missing("app/old/**")` is declined by name, so a path that is dead on purpose has no way
  to be right in eess-py either.
- **eess-ts asks the disk already** for a rule of absence ([bug 0355](../bugs/fixed/0355-a-cardinality-rule-cannot-tell-none-exist-from-my-selector-broke.md)) and for a ban whose glob misreads a name ([bug 1118](../bugs/fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md), [bug 1142](../bugs/fixed/1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md)). `doctor` names an empty layer and exits 1; it names no dead ban.
- **`agentGuardrails` fails on an entry of `ruleFiles` that matches no file**, "so the list cannot rot in silence", and says nothing of its own three defaults. That is the answer below, in small.

## Method

1. **The count of 175 globs** was made beside this spike and is kept outside the repository, since it names the projects. Four projects, 159 globs in conditions and 16 in what a selection leaves out. Only its numbers
   are used here.
2. **A prototype** of the check, some 40 lines of JavaScript over the released eess-ts: a built rule shows its globs with their kinds. It is a scratch script and is deleted.
3. **Projects made for a question**: a folder of three features, a repository with a generated folder and a clone of it, and this repository's own rules.

## 1. What is asked, and against what

**Dead** is what none of these has: a file the project reads, an import of the project (by its text or its path), a file on disk under the repository, an installed package's folder.

| asked against                                     | red in the four projects                                                                        |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| the files the project reads                       | 12 healthy bans across the packages of one workspace, and 5 healthy exceptions in 11 of 18 runs |
| those and the disk                                | none of these. 11 globs, each by itself                                                         |
| those, and packages by whether they are installed | 38 more, 37 of them bans in advance                                                             |

So the disk is asked, and a package is never asked whether it is installed.

**What a package is must be decided by the text**, and one form cannot be. `fastify`, `@scope/name/**`, `node:fs` and `**/node_modules/…` are packages. `src/…` is a path, for `src` is there. But this repository writes `**/ts-morph/**` and
`**/picomatch/**`, and means packages; a second of the four projects has one more. The two here are red in the prototype, which does not look in `node_modules`. So the names in `node_modules` are to be listed (no walk), and the glob is alive where one is met. That is not built in the prototype. Where the package is not installed the finding says to write the package's name.

**The disk is not the same on two machines.** Measured with `notImportFrom('src/generated/**')`, where git ignores the folder:

|                        | not declared  | declared, "expired" asks the disk | declared, "expired" asks what the project reads |
| ---------------------- | ------------- | --------------------------------- | ----------------------------------------------- |
| where it was generated | green         | **red: expired**                  | green                                           |
| in a fresh clone       | **red: dead** | green                             | green                                           |

With one ground for both questions no spelling is green on both machines. So the two are asked of different grounds: dead of the widest, expired of what the project reads. (Where the tsconfig itself takes in a folder that a build makes, the project reads other files on the two machines, and this does not help.) It costs nothing in
safety. A declaration never turns the ban off: an import of the folder is found, declared or not. The first red in a fresh clone stays, and so would one in a workspace of which only a part is checked out. The finding says that the folder may be one that a build makes.

**The cost** is one walk of the disk for a project with a glob that no file of it meets: 41 to 47 ms for this repository (10,261 files, build folders and `node_modules` left out), and as much in the engine's own walk (40 ms).
A walk that gives up (500,000 entries) is a finding and no pass, as [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) has it. A declared target needs no walk, so there is always a way out.

## 2. One glob of several

**Each argument by itself. Alternatives in braces count as one.**

| the measure                         | red in the four projects | of these a mistake |
| ----------------------------------- | ------------------------ | ------------------ |
| each glob by itself                 | 11                       | 1                  |
| one living glob of a call is enough | 5                        | 1                  |

The six between are no mistakes: another spelling of a target that is there. Four of them begin with `../`. Those are asked of an import's text and name no place on disk, so they are not asked here
([bug 1181](../bugs/fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md) has them). The other two are a file without its ending and with `.js`, beside the right one. They ban nothing (`notImportFrom('src/infra/db')` finds no `../infra/db.js`), and the answer is to delete them. That leaves seven.

The measure alone would choose "one is enough". The reason against it is the commonest way to write a ban, a list: in `notImportFrom('src/legacy/**', 'src/infar/**')` the living glob would hide the dead one, which is the fault itself. eess-py takes each by itself and braces as one
(`files("app/{db,old}.py")` is quiet, `files("app/db.py", "app/old/**")` is red).

What the four projects would do about the seven: mend one, declare one (a deleted file that must stay deleted), delete five (the two dead spellings, and three exceptions that except nothing: point 4).

## 3. The declaration

```ts
modules(p)
  .that()
  .resideInFolder('src/app')
  .should()
  .notImportFrom('src/legacy/**')
  .expectMissing('src/legacy/**')
slices(p)
  .assignedFrom(layers)
  .should()
  .respectLayerOrder('ui', 'domain', 'data')
  .expectMissing('data')
layeredArchitecture(p, { layers, expectMissing: ['data'] })
```

- **Its words:** `.expectMissing(…)` and `.expect_missing(…)`, one or more, each the exact text of a target that the rule names: a glob as written, or a layer's name. eess-py's keeps its names and gains the globs of `files(…)`.
- **It is stale** where the rule names no such target. **It has expired** where a file that the project reads meets it, or the layer has a file. Both are findings that nothing lowers.
- **Each run lists it**, as eess-py's does: "not checked, so that a misspelling would pass: `src/infar/**` (`src/infra` is there)". The words in brackets are new: a near name is said again at every run.
- **What it cannot name:** a layer that is not in the rule's own list ([bug 1208](../bugs/fixed/1208-a-layer-name-that-is-not-in-the-rules-own-list-is-passed-over.md)), a folder that is there without its `/**`, and a scope alone ([bug 1207](../bugs/fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md)). None of these can be meant.

**What stops an agent from declaring its own misspelling?** For a slip of the hand, the near name. For a wrong word, nothing.

| measured with the prototype on this repository's folders    | the right folder first | among those offered | not offered |
| ----------------------------------------------------------- | ---------------------- | ------------------- | ----------- |
| 991 slips of one letter, the glob from the project's folder | 991                    | 0                   | 0           |
| the same, as `**/name/**`                                   | 980                    | 11                  | 0           |

Of 17 names such as one bans in advance (`legacy`, `old`, `infra`, `v1`, …) none had a near name from the project's folder, and three did as `**/name/**` (`v1` beside `v2`). So where a near name is found, the finding offers that and does not mention the declaration, as
eess-py does already. It is still accepted there, since `**/v1/**` beside `v2` is a right ban.

The one real mistake was of the other kind: the rule's own reason names a class, and the file that holds it has another name. No near name, and "never was there" in the whole history, which is also what a ban in advance looks like. A person found it by reading the reason. So the finding shows the rule's reason beside the
dead glob and says: "find the file that this is about; if there is none yet, declare it". That is as far as a tool can go.

## 4. What is left out, and what is allowed

**In, for what the author writes, and last.** `not(resideInFolder('src/old/**'))` over nothing makes a rule stricter and hides nothing today. The reason to say it is the reason 2.0 makes a stale `.excluding()` an error (pull request 534): it is a permission that waits, and the next folder of that name is let through without a word. The
same is true of a dead entry in `onlyImportFrom(…)`, of which the four projects have none.

Of the 16 globs left out in the four projects three are dead, all in this repository's own rule files: two except files that were deleted this month, one a folder that was planned and is not coming. eess-py fails on both kinds. But no rule is green that should be red without this, so if something must give way, it is this.

## 5. Our own presets

| what the preset writes                                                               | in a project that did nothing wrong                                                     | so                                  |
| ------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------- | ----------------------------------- |
| `agentGuardrails`: `**/*.rules.ts`, `**/*.test.ts`, `**/*.spec.ts` left out          | red under point 4 where a project has none                                              | never asked                         |
| `strictBoundaries` with `isolateTests`: `<each other feature>/**/*.test.*` forbidden | red where one feature has no tests: measured, 2 findings in a project of three features | never asked                         |
| `layeredArchitecture`: the other layers, in `onlyHaveTypeImportsFrom(…)`             | an empty layer is named a second time, by the text of its glob                          | said once, as the empty layer       |
| `layeredArchitecture`: an empty layer                                                | red, and nothing in the rule file can call `.expectMissing()` on a preset's rules       | the preset's option `expectMissing` |
| `init --preset layered`: example folders                                             | red until they are pointed at real ones, which its comment asks for                     | right as it is                      |

The line is who wrote the glob: a preset marks its own, and only the caller's words are asked. (The `isolateTests` project is red today already, for the same feature: its rules select no file there.)

## 6. What the ADR then says

[ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) is Proposed and binds nothing. Pull request 534 changes it on its own branch, so this text is given here, and goes into the ADR after that merge.

> 1. **What is excepted is resolved against what it is taken from.** An exclusion against its rule's findings (the stale half is decided by the ADR of pull request 534). A folder or a file that a selection leaves out, and one that an import is allowed to reach, against the ground of rule 3. One that names nothing is a finding: it is a permission
>    that waits for code nobody has written. An exclusion that would except everything is a finding, whatever the rule found today.
> 2. **A name is resolved in the list it comes from.** Where the rule itself holds the list, as a slice rule holds its layers, a name that is not in it is a finding and no declaration lowers it. An exact name of a declaration in the code is resolved to one that the checker can see; what it cannot see past is disclosed as a limit ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)), not refused.
> 3. **A glob stays a glob, and each one that an author writes names something, or is declared missing.**
>    - It names something where a file that the project reads, an import of the project, a file on disk or an installed package meets it. Alternatives in braces are one glob; arguments are each their own.
>    - Where nothing does, the rule has a finding, whether the glob forbids, narrows, allows, leaves out or gives a layer its files. It shows the nearest name that is there, before anything else.
>    - `expectMissing` says that it is meant. It is a finding where the rule names no such target, and where the project reads a file that meets it. Every run lists it.
>    - A package written by its name is not asked whether it is installed. A glob that a preset writes by itself is not the author's, and is not asked.
>    - A rule of absence is answered as before: its selection may match nothing where the disk agrees.

Rule 4 stands. The sentence that goes is rule 3's "An absence rule (`.notExist()`, `notImportFrom`) may match nothing by design", for the half that is `notImportFrom`. The row C3 of its table, `gated` today, becomes two: the dead glob of a selection and of a rule of absence stays `gated`, and that of a condition or a layer is `pending`. The two bugs beside this spike need no ruling: they are facts, not intentions.

**The work, each item about an hour.** No plan is written before the ruling, and no number is taken.

| in a 1.x: nothing that is right turns red                                                                                                                 | in 2.0                                                                                                                                                   |
| --------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| a. [bug 1207](../bugs/fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md): the folder and the scope without `/**` | f. a dead glob of `notImportFrom` and `onlyHaveTypeImportsFrom` is a finding, asked for by the host's plan, so that an older eess-ts is not judged by it |
| b. [bug 1208](../bugs/fixed/1208-a-layer-name-that-is-not-in-the-rules-own-list-is-passed-over.md): a layer's name that is not in the list                | g. an empty layer among living ones is a finding, and a name that `matching()` did not find; the presets' own globs marked, and their option             |
| c. `.expectMissing()` in eess-ts: stale, expired, listed in each run                                                                                      | h. what is left out, and what is allowed                                                                                                                 |
| d. `.expect_missing()` takes the globs of `files(…)`, and its findings say the near name                                                                  | i. the guide for the upgrade and the pages that teach a ban, and the trial on copies of the real projects                                                |
| e. `doctor` names each dead target, its near name and the two ways out                                                                                    |                                                                                                                                                          |

c, d and e are one plan; f, g, h and i another. In c the declaration is judged before the guard exists: it says nothing new of a dead ban, and it fails the day the folder comes.

## 7. In 2.0, or later

**In 2.0.** The guard turns a right rule red, a ban made in advance, so it is a break and needs a `major` (`RELEASING.md`). 2.0 says that an exclusion which excludes nothing is an error. That a ban which bans nothing passes beside it is the same promise kept in
half, and a second `major` for the other half makes every project upgrade twice. 2.0 would wait for: the ruling on rule 3, c and e in a 1.x before it, then f, g and i. h can be left out. Pull request 534 needs none of it and stays as it is.

**If the ruling does not come before 2.0 is otherwise ready, 2.0 goes without it.** a to e are worth having alone: they need no `major`, and a finds one of the three mistakes that the four projects have, by a fact and with no declaration. [Bug 1196](../bugs/1196-three-imports-whose-path-is-not-the-file-that-is-named.md) is the second. Only the third needs this guard.

## What speaks against it

1. **It finds little.** One mistake in 175 globs. The other two that the projects have are a scope alone ([bug 1207](../bugs/fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md)) and a package whose types lie elsewhere ([bug 1196](../bugs/1196-three-imports-whose-path-is-not-the-file-that-is-named.md)). No check for a dead target finds the second.
2. **The one it finds, it cannot explain**, and it offers the way to silence it (point 3).
3. **The verdict depends on the checkout** until the target is declared (point 1).
4. **A first folder that is misspelt still passes:** `sr/infra/**` reads as a package named `sr`. eess-py has two words, `files(…)` and `modules_named(…)`, and so no such question. The same two words in eess-ts would close it. That is new API and another decision.
5. **ts-archunit gave up both.** Its guard of an empty slice fired on right projects (a layer not created yet, its own scaffold) and was withdrawn; its guard of a ban was refuted by the ban of a folder that is not there yet. What is new is the declaration, the disk as ground, and the presets' own globs left alone. Its third case, a repository with one feature, is not asked here: one living slice and no empty one is right.
6. **Guard 2 has no measurement from real rules.** In the two projects whose rules could be read again, one rule uses layers. It rests on ts-archunit's experience and on `crossLayer()`, where an empty layer is red today.
7. **The sample is small**: four projects, one house's style.

Why yes all the same: a ban that never worked is worse than a red that is answered in one line, and the ban in advance **of a folder**, which refuted the guard in ts-archunit, does not occur once in the four projects. They ban packages in advance, and packages are not asked.
