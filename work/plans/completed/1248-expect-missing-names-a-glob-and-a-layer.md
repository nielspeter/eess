# Plan 1248: `expectMissing` names a glob and a layer, in eess-ts and eess-py

## Status

- **State:** Done — built 2026-12-30 in three pull requests: pieces 1 to 3 (#561), 4 with 5, 6 with 7. [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) rules 1 to 3 are Accepted by the session that leads this work; the owner may overrule them at the merge. The guards themselves are [plan 1249](../1249-a-dead-target-is-a-finding.md).
- **Priority:** High — it ships in a 1.x, before the guards of [plan 1249](../1249-a-dead-target-is-a-finding.md), so that a project is green on the day it takes 2.0. Without it the guards leave a right rule with no spelling that is green.
- **Effort:** Medium — seven pieces of about an hour, each reviewed in one sitting; two or three pull requests.
- **Created:** 2026-12-30
- **Context:** [spike 1206](../../spikes/1206-a-target-that-names-nothing.md) with its amendment, items c, d and e; [ADR-014](../../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) for the receipt, [ADR-027](../../../adr/027-every-host-language-writes-every-dialect.md) for the description both are made from.

## Problem

An author who forbids a folder that is not there has no way to say that it is meant. In eess-ts there is no such word at all. In eess-py `.expect_missing()` takes dotted names, and `not_import(files("app/old/**")).expect_missing("app/old/**")` is declined by name.
So a guard against a dead target can not be built: it would turn a right rule red and leave it so.

## What it is

```ts
modules(p).should().notImportFrom('src/legacy/**').expectMissing('src/legacy/**')
modules(p).should().notImportFrom('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' })
slices(p).assignedFrom(layers).should().respectLayerOrder('ui', 'data').expectMissing('data')
```

```python
modules(p).not_import(files("app/v1/**")).expect_missing("app/v1/**", not_="app/v2")
```

- **The signature, settled now, for it cannot change in a 1.x:** one or more texts, or one text and `not`. `not` is one name or a list of them, written as the finding shows them. In Python it is `not_=`, since `not` is a word of the language and the family writes `and_`.
- **It names** one of these, by its exact text:
  - a glob in `notImportFrom()` or `onlyHaveTypeImportsFrom()`, and what is built on them;
  - a key of `assignedFrom()`, or a layer of `crossLayer()`;
  - a name in `notDependOn()` or `respectLayerOrder()` after `slices().matching()`;
  - in eess-py, the glob of a `files(…)` target, as well as the names it takes today.
- **It does not name a package**, `knex` or `@scope/name`: eess-ts refuses that by name, for a ban on a package is never held to be dead, installed or not and imported or not. Allowing it later is no break; the other way round is.
- **One half of a brace is not named by itself.** `'src/{infra,legacy}/**'` with a dead `legacy` is written as two globs, and the second is declared. So a text is always one that stands in the rule, and _stale_ is decided by comparing two texts.
- **Its findings, which nothing lowers:** _stale_ (the rule names no such target), _expired_ (a file that the project reads meets it, or the layer has a file; or the glob names a folder of such files as it is written, `**/infra`, and reaches nothing in it), _hides what is there_ (the glob, read from another folder, `src` or a package's own, meets a file that the project reads or imports, and `not` does not answer for it), and _a near name_ (something that the project reads is one letter off, and `not` does not name it). The last two offer the whole glob to write first, and then
  the declaration with `not`. The third was not in the plan: the review of the second pull request found that `.expect_missing("shop/legacy/**")` passed with a banned import of `src/shop/legacy` there, and a run found the same in eess-ts.
- **What is near** is a name that is one slip of the hand (a letter added, dropped or changed, or two neighbours that changed places) from the first name in the glob that the project reads nothing by, beside the same folder. It is written as the glob is, up to that name: `src/v2` for `src/v1/**`, and `**/v2` for `**/v1/**`, however many folders of that name there are. The finding adds
  one place where it is.
- **An answer is never stale.** `not: 'src/v2'` is taken where `src/v2` is not there, so nobody can be trapped by it.
- **It judges nothing new of a ban that is not declared.** That is [plan 1249](../1249-a-dead-target-is-a-finding.md).

**All three findings are asked of what the project reads and imports, never of the disk.** So a declaration needs no walk, and its answer is the same in every checkout that reads the same files.

## Pieces

1. **The kernel: what is near.** The count of letters between two names (`distance` in `native/crates/eess-py-native/src/defined.rs`) moves into `native/crates/eess-kernel-native`, unchanged, and eess-py calls it there. The search for the nearest name of a glob goes beside it, with the words of the three findings. [Bug 1241](../../bugs/fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md) brought such a search to eess-py (`near_to` in `globs.rs`: the first name nothing matches, at most a third of its letters apart, the nearest first, five at most). It counts by the kernel's `distance`
   now, and stays beside the kernel's search, for the two answer different questions: it looks for what may have been meant, under a finding that is red already, so it may guess widely; the kernel's makes a declaration red, so it takes one slip alone. Rust alone, with its tests. Its measure: each letter of the own name of each folder of this repository dropped in turn, and the right folder comes first. The spike did that with a prototype: 991 of 991.
2. **eess-ts's engine:** the step in the plan of a modules rule, a slices rule and a `crossLayer()` rule, and the three findings. Red first through a plan. A pair of `crossLayer()` with a declared layer compares nothing and is no finding; the receipt names the layer from piece 5 on, as it does each declared text.
3. **eess-ts's host:** the method with its overloads, `native/api/eess-ts.json` (from which a Python builder of eess-ts would be made; there is none today), and the reference page. No recorded cases: the oracle, stock eess 8595143, has no such step, so the crate's tests and the public ones hold it (`scripts/api/not-replayed.json` names the three steps).
4. **eess-py:** a glob of `files(…)`, and `not_`. Its three findings are the kernel's, and it is asked of the files that the walk kept. A glob that is at fault itself (`app/infra`, for what is in the folder; `shop/legacy/**`, written from the source root `src`) is red, declared or not. A rule of absence over such a selection stands ([bug 1264](../../bugs/1264-a-rule-of-absence-written-from-src-passes-over-what-is-there.md)). The finding of a dead `files(…)` names the declaration as its second way out.
5. **What a run says.** Each command's run lists what is declared, and the receipt carries it (`declaredMissing`) beside `declaredEmpty`. On the terminal and in `github` it is one line; in `--format json` it is one of the `notes`, and the rule's entry in `rules` has `declaredMissing`, as eess-py's document has both. eess-py's entry has each declared text, with how often an import was let by on it.
   Every door that reads a rule was asked over a declared glob, slice and layer. `doctor` and `diagnose()` were wrong: a rule over modules could not be diagnosed, and a declared layer was told as a dead glob. Both read the declaration now; a glob whose text is at fault is told all the same.
6. **`explain` and `doctor`.** `explain` shows each rule's declarations. `doctor` names each dead target, its near name and the two ways out, and says by which ground a living one is alive (project, import, disk, package), so that "alive by a leftover folder" can be seen. This piece builds the ground that [plan 1249](../1249-a-dead-target-is-a-finding.md)
   asks, and two faults of today's walk do not go into it: it answers "not determined" where a glob's **text** holds the name of a folder that the walk leaves out (`src/routse/**` beside a folder `out`), and it does so for a glob that names such a folder.
   Built as `eval/targets.rs`. Each argument and each alternative in braces is asked by itself, in this order: what the rule declares, the project's files, its imports, an installed package or one that a `package.json` asks for, the files on disk. Four kinds of glob are "not asked", with the reason: one name alone, a path that may
   be in a package that is not installed (its first name is no folder's), one that begins with `..`, and one with nothing but `**/` before a folder that the walk leaves out. `check` says what it said.
   A trial on real projects before the merge found 32 false findings from four globs in the rules of one project, `@vendor/*` and `@vendor/*/**` among them, and `node:*` was told too: a name was taken for a package's only where it was written in letters. The first name is now read as it is, with its stars, and one with braces is as many as it has halves.
7. **The guide**, in both languages, with the limits that the ADR names and what to do about each. The changesets, `minor`.

## What each door says

Asked once at every door, over one rule file with a declared glob, slice, name of a slice and layer, and over one in which each declaration is wrong (a near name, an expired slice, an expired layer). The question found three faults that no unit test had: `doctor` and `diagnose()` could not read the step, the second run under `--watch` listed the first run's declarations again, and a stale declaration was quiet at every door of eess-py where the project has no Python file.

| Door of eess-ts                         | Right                                            | Wrong                                                                                           |
| --------------------------------------- | ------------------------------------------------ | ----------------------------------------------------------------------------------------------- |
| `check`, terminal and `github`          | green, one line lists them                       | red, a finding for each                                                                         |
| `check --format json`                   | in `notes`, and in each rule's entry             | red                                                                                             |
| `check --changed`, a file changed       | green                                            | red: no filter takes them                                                                       |
| `check --watch`, two runs               | green, and each run lists its own                | red in both                                                                                     |
| `baseline`                              | 0 entries                                        | exit 1, accepts none                                                                            |
| `check --baseline`                      | green                                            | red                                                                                             |
| `explain`, three formats                | the rules, each with what it declares            | the same: it judges nothing                                                                     |
| `doctor`, two formats, and `diagnose()` | no finding, and `doctor` counts them as declared | the wrong declaration is told by `check`; a dead ban or layer that is not declared is told here |
| `checkAll()`, `.check()`, `.warn()`     | pass                                             | throw, `.warn()` too                                                                            |
| `.violations()`                         | none, with `declaredMissing`                     | a finding for each                                                                              |

| Door of eess-py                     | Right                                | Wrong                   |
| ----------------------------------- | ------------------------------------ | ----------------------- |
| `eess check`, terminal and `github` | green, one line lists them           | red, a finding for each |
| `eess check --format json`          | in `notes`, and in each rule's entry | red                     |
| `eess check --baseline`             | green                                | red                     |
| `eess baseline`                     | 0 entries                            | exit 1, accepts none    |
| `rules_test()` in pytest            | green; `-rP` shows the line          | each test red           |
| `.check()` and `.warn()`            | pass                                 | raise, `.warn()` too    |
| `.violations()`                     | none, and the line in `notes`        | a finding for each      |

## Test inventory

- each finding at `violations()`, `check()` and the command, in eess-ts and eess-py, and that `.warn()`, `.excluding()`, a baseline and `--changed` lower none of them;
- the near name: answered, answered with a name that is not there, answered with the wrong name (red), a second near name that comes later (red);
- a declaration never turns the ban off: an import of a declared target is found;
- the run's line in each format, and the receipt;
- a sabotage row for each finding, and for each ground of `doctor`;
- an older eess-ts on this engine, and this eess-ts on an engine that does not know the step: refused by name.

## Settled

- **`doctor` exits 1 on a dead target from piece 6 on.** `docs/cli.md` says that it is no gate, so it is no break; the changeset says it all the same.
- **`crossLayer()` has the same word**, `.expectMissing('data')`: it names which layer, and it expires when that layer has a file. `.expectEmpty()` there stays as it is.
- **What the walk costs `doctor`** is measured in piece 6, on the largest project at hand, before that piece is done. It is 41 to 47 ms for this repository.

## Out of scope

- **A near name of a dotted name in eess-py is said and is no error in a 1.x.** `.expect_missing("app.v1")` beside `app.v2` is right and green today, and turning it red is a break. It comes with [plan 1249](../1249-a-dead-target-is-a-finding.md).
- The presets' option: no rule of a preset can be red for a dead target before [plan 1249](../1249-a-dead-target-is-a-finding.md).
- What is left out and what is allowed ([ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) rule 1).
