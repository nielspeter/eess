# Plan 1249: a dead target is a finding, and so is an empty layer

## Status

- **State:** Draft — not Ready: [plan 1248](./completed/1248-expect-missing-names-a-glob-and-a-layer.md) released in a 1.x, and "To settle before Ready".
- **Priority:** High — a ban that never worked is green, in released code. It turns a right rule red as well (a ban written before the folder is there), so it goes into a `major`: 2.0, if both conditions are met by then. If not, 2.0 goes without it.
- **Effort:** Large — eight pieces of about an hour, each reviewed in one sitting; three pull requests.
- **Created:** 2026-12-30
- **Context:** [spike 1206](../spikes/1206-a-target-that-names-nothing.md) with its amendment, items f, g and i. Items a and b need no ruling and are built on a branch of their own.

## Problem

`notImportFrom('src/infar/**')` is green over every import from `src/infra`, and so is `respectLayerOrder('ui', 'data')` where the glob of `data` finds no file. Neither `check` nor the receipt says it. In four real projects one glob of 175 is such a ban, and it never worked.

## What it is

- **A forbidden target is dead** where none of these meets it: a file that the project reads, an import of the project by its path or its text, a file on disk under the repository, the folder of an installed package. It is asked for `notImportFrom()`, `onlyHaveTypeImportsFrom()` and what is built on them, and for no other condition.
- **The disk is a ground of the guard, and never of the declaration.** `.expectMissing()` ([plan 1248](./completed/1248-expect-missing-names-a-glob-and-a-layer.md)) is asked of what the project reads and imports alone. A file on the disk that the project does not read keeps the guard quiet, and does not make a declaration expire: a declaration that answers otherwise in two checkouts is one that nobody can keep right. The two are not to be made alike.
- **A layer is dead** where no file that the project reads meets its glob, whether or not the disk has the folder. The finding says where that folder is and what keeps it out, in `doctor`'s words of today.
- **A name after `slices().matching()`** that is none of the folders found is asked as a forbidden target in `notDependOn()`, and as a layer in `respectLayerOrder()`.
- **A name that `assignedFrom()` does not define is told wherever a condition says it** (rule 2, with no declaration for it). In a 1.x `respectLayerOrder()` passes over it while two or more of its names are defined, as its documentation always said, and one order may be kept for several packages. So a misspelt layer is silent until then, and the
  guide says what to write instead: the order filtered by the keys of the map.
- **Each argument by itself, and each alternative in braces**, but for a file's ending (`*.{ts,tsx}`). That closes [bug 1241](../bugs/fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md) for what a rule forbids. In a selection it stays that bug's.
- **An error that nothing lowers.** It shows the rule's reason, the nearest name, and the two ways out: mend it, or declare it.
- **A search that ends "not determined" is a finding**, never "there" ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)). A declared target is not searched for, so there is always a way out.
- **Not asked: `**/dist/**`**, and every glob with nothing but `**/` before a folder that the walk leaves out. `pakcages/a/dist/**` is asked, for its first part.
- **The host asks for the guard in its plan**, so that the engine's part can be merged, and released in a 1.x, before the `major` that turns it on ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3).

## Pieces

1. **The guard of a forbidden target**, over the ground that [plan 1248](./completed/1248-expect-missing-names-a-glob-and-a-layer.md)'s `doctor` built: the finding, each argument, each alternative. Red first at `check()` and at the command.
   It takes in what items a and b of the spike leave silent, for a 1.x may not turn a live ban red: a glob that is a folder's name and no file of it, at any depth (`'**/infra'` beside `src/infra`) or as a set (`'src/inf*'`, `'src/@(infra|legacy)'`), and a scope as a set
   (`'@ac*'`, `'@{acme,b}'`). Each is dead by the ground's own rule, since a folder is no file. The finding then says `/**`, as eess-ts's finding for `'src/infra'` does. What Node itself is imported by (`'**/events'`) belongs to the ground, as an installed package does.
   One name alone (`'infra'` beside a folder of that name) stays silent: it is how a package is written, and that is not asked.
2. **The guard of an empty layer** among living ones, the names after `matching()`, and a name in an order that `assignedFrom()` does not define.
3. **The presets.** Each glob that a preset writes by itself carries a mark, on the glob and not on the rule: `agentGuardrails`' three patterns, `strictBoundaries`' folders and test files, the other layers in `layeredArchitecture`'s type-import rule. The mark is on the `/internal` door alone. The caller's own words are
   asked: a dead `shared` under `strict`, a dead key of `restrictedPackages`, and a scope alone among its packages are quiet today. That preset makes a rule of each package, so of `['@acme', '@acme/**']` it has to say to the first rule that the second is there.
4. **The presets' option** `expectMissing`: any text that the caller wrote, not a layer's name alone, each a text or `{ target, not }`. _Stale_ is asked once over the whole preset, since most of its rules do not name that target. A preset of somebody else's takes the list as its own argument and hands it on, and `docs/presets.md`
   shows it.
5. **eess-py.** A dead `files(…)` target is red there already. Each half of its braces is asked since [bug 1241](../bugs/fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md), in a 1.x, but only where a dead one can make a pass wrong: in `reside_in`, and in `files(…)` that `not_import` forbids. Left for 2.0: a half in `do_not_reside_in`, in the project's `ignore`, and in `files(…)` that `only_import` allows. There a dead half makes the rule stricter, but for a rule that ends in `expect_non_empty()`, which the files it meant to leave out can meet. New too: the error for a near name of a declared dotted name.
6. **The proof that the guard can fail**, in this repository's own gate. The guard fails open where a ground is too wide, so: one planted target for each ground (project, import, disk, package) that is alive by that ground alone, one that is alive by none, a sabotage row that makes each ground answer "there", and a dead ban and an
   empty layer planted in the repository's own rules, in `scripts/check-nonvacuity.mjs`.
7. **The guide for the upgrade**, and each page that teaches a ban. It names the limits of the ADR with what to do: generate first; hand the declared list to a rule function that runs over several trees; `**/src/…` for a first folder. It says that CI's answer is the one that counts, and that watch mode sees a target that comes or
   goes in another package at the next save.
8. **The trial on copies of the real projects**, before the release: each finding read by hand, and right or wrong. The spike's count is what it is held against: one mend, one declaration, five deletions. A finding on a right rule that has no way out stops the release of this plan.

## Test inventory

- for each ground, a target alive by it alone, through the public door;
- a layer with a folder on disk and outside the tsconfig: red, and the finding names what keeps it out;
- `**/dist/**` quiet with and without a `dist` on disk, and `pakcages/a/dist/**` red;
- a selection as it was: a dead one red with `expectMissing` beside it, and `or(live, dead)` quiet;
- `onlyImportFrom()`, `dependOn()` and `onlyBeImportedVia()` answer as before;
- a project of one feature under `strictBoundaries` with `isolateTests`, and one with no `*.rules.ts` under `agentGuardrails`: green;
- the last file of a banned folder deleted: red in that change;
- a plan that does not ask for the guard: the answers it has today.

## To settle before Ready

- **Which release.**
- **What a rule file with many dead globs costs.** The walk is made once for a run. Measured in `doctor` on this repository, 10,753 files on disk that the walk reads: about 60 ms for each dead glob, and nothing to measure for one that is alive. Where those 60 ms go is not measured.
- **A `'!…'` in a list of what is allowed.** An `onlyImportFrom()` that can find nothing for a `'!…'` in it is a finding ([bug 1260](../bugs/fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md)), told where the text of the globs proves it. What is left is silent in 1.x, and finds fewer imports than it reads as: `'src/shared/**', '!src/infra/**'` (one from `src/infra` and none from anywhere else), `'src/app/**', '!**/*.test.ts'` (a test outside `src/app` and no more), `'!src/**', '!src/infra/**'` (what is in `src/infra` alone), `'!src/infra/**', '!src/old/**'` and `'!zod', '!lodash'` (only an import that both name, for each `'!…'` allows what the other takes out; what to write is `.notImportFrom('src/infra/**', 'src/old/**')`). A 2.0 reads the list as people read it, a `'!…'` taking out of what the others allow, or asks for the two steps. The first changes what a green rule means, and `'!src/infra/**', 'src/infra/index.ts'`, which means "all but the folder, and its index" today, would allow nothing. The second turns a rule red that finds what it is meant to, `'!src/infra/**', '**/index.ts'`. `onlyBeImportedVia()` is the same. Of what is silent in 1.x, the first form to tell is a star beside letters in the `'!…'`: `'**', '!**/*.test.ts'` finds nothing, and [bug 1260](../bugs/fixed/1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md)'s finding reads plain names, `*`, `**` and one pair of braces alone. There is a script that judges it, random lists over 66 forms of a glob, each list that is told asked of what eess-ts 1.4.0 finds. It is outside this repository, and is to be brought in with that form.
- **An alias under `paths` is called a package.** `.expectMissing('@app/legacy')` is refused as one, by `is_a_package` in `native/crates/eess-ts-native/src/eval/missing.rs`. The guard has to use the same function, or it asks for a declaration that is then refused.
- **The guard's question is built**, for `doctor`: `Targets` in `native/crates/eess-ts-native/src/eval/targets.rs`, with a ground for each living glob. The guard asks the same one.
- **A glob that begins with `..` is not asked.** `'../../packages/x/src/**'` is matched against an import as it is written, from whatever file writes it, so no one path on the disk is its own. `doctor` says that it was not asked. A slip in it is silent.
- **What may be a package that is not installed is not asked**: one name (`'eslint-*'`), and a path where no folder has the name that it begins with (`'@vendor/**'`, `'moment/locale/**'`). So a slip in the first folder, `'scr/infra/**'`, is silent too, as the ADR says.
- **Near names are told one a round.** `.expectMissing('src/v1/**')` beside `v2`, `v3` and `v4` is three rounds. All of them at once is better, in the kernel (`Missing::unanswered`), for both languages; `not` could take a glob for them as it does for a glob that is written from another folder.
- **The folder question reads the texts of imports too.** `'**/fp'` beside an import of `lodash/fp/x` is told that the folder `lodash/fp` is there. A narrower glob is the way out today; the guard should not tell it so.

## Out of scope

- What a selection leaves out and what an import may reach ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) rule 1).
- A slip in the first folder of a glob that could be a package's name. The ADR names it as a limit.
- eess-md, eess-mermaid and eess-gherkin. eess-md's `expectEmptyRoots` is the twin of the declaration already.
