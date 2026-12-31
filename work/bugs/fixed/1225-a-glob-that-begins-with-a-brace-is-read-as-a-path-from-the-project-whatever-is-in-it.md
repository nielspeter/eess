# Bug 1225: a glob that begins with a brace is read as a path from the project's folder, whatever is in the braces

## Status

- **State:** Fixed — 2026-12-31, on `braces-are-the-globs-they-make`: a glob with braces finds what each glob that they make finds by itself, and what it found as written.
- **Severity:** High. **A false green**, in released code, for a glob that reads as a real rule: `notImportFrom('{/work/p/src/infra/**,/work/p/src/old/**}')` finds no import, and each of the two globs by itself finds its own.
- **Origin:** self-found, building [bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md)
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-31

## Symptom

`src/app/a.ts` imports `../infra/x.js` and `../old/x.js`. `R` is the absolute path of the folder of the `tsconfig.json`, `app` in its repository. On eess-ts 1.4.0:

| the glob of `notImportFrom()`          | the answer                        |
| -------------------------------------- | --------------------------------- |
| `R/src/infra/**`                       | found 1                           |
| `{R/src/infra/**,R/src/old/**}`        | **found 0**                       |
| `R/src/{infra,old}/**`                 | found 2                           |
| `**/app/src/old/**`                    | found 1                           |
| `{app/src/infra/**,**/app/src/old/**}` | **found 0**                       |
| `../infra/**`                          | a finding that says what to write |
| `{../infra/**,../old/**}`              | **found 0**                       |

In a selection some of it is loud: `.that().resideInFolder('{R/src/infra/**,R/src/old/**}')` selects nothing, and the rule says that it examined nothing.

**Corrected on 2026-12-31.** This record said that `{src/infra/**,src/old/**}` is right, and `{**/infra/**,**/old/**}` for a file under the folder of the `tsconfig.json`. The first is right in a ban, and not in `resideInFolder()`: there it passes over the files that lie directly in `src/infra` and `src/old`, and a rule is green beside them. The second passes over a folder `infra/` or `old/` that lies directly beside the `tsconfig.json`.

**What to write on 1.4.0:** what the globs share before the braces, `R/src/{infra,old}/**`, or two globs.

## Root cause

A glob was read as one text, and its braces only after that. Four things in a half are read otherwise in the braces than in the glob by itself:

| in a half                  | by itself                                   | in braces, on 1.4.0                                                                |
| -------------------------- | ------------------------------------------- | ---------------------------------------------------------------------------------- |
| the beginning, `/work/p/…` | says by which names a path is asked         | the glob begins with `{`, so every half is asked from the project's folder         |
| `**/` that opens it        | no folder or more before the name           | one folder or more: `infra/x.ts` is passed over                                    |
| `/**` that closes it       | the folder or the package itself, and below | below it alone: `src/infra/x.ts` in `resideInFolder()`, `import 'zod'` of `zod/**` |
| `../`                      | a step up, which has a finding of its own   | a range of letters, `{a..c}`, which takes every half with it                       |

The first is eess's own (`PathGlob::file` in `native/crates/eess-kernel-native/src/path_universe.rs` read the first letters of the whole). The other three are picomatch's, which the kernel's `Glob` follows: a shell and minimatch write the globs out first, and each is itself then.

## Fix

**The reading.** Braces with a comma in them are the globs that they make. A path glob holds for what one of these holds for by itself, and for what it held for as it was written. After a `!`, for what none of that does.

- `{a}` has no comma, and `{1..3}` is a range: both are as they were. So are braces that are escaped, in a class or in a group, and before a `+`. A `!` that opens a half is a letter there, as it was, and the half is no glob of its own.
- `..` as a step of a path in a half is no range.
- What the glob held for as written stays. That is more than the halves in two forms: one that begins with `*/` is read from the project's folder in braces, and by itself from the top of the disk; and `{@scope/*,zod}/**` names the packages of the scope themselves, where `@scope/*/**` names what is below them.

**The limit.** Braces in braces multiply, so one glob may make 256. More is refused with their number and what to write ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)): a rule that was not read is no pass.

**Each half is asked for the faults of its text**, as a glob of its own is:

- In a selection, in `inFolder()` of a detector and in `strictBoundaries()`: one that begins with `./`, `../` or `*/` can match no path in any project, and is a finding that names it.
- In an import condition or filter: one that is written like the import, `../infra/*` ([bug 1181](./1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md)), and one that is a folder's own path or a scope alone ([bug 1207](./1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md)). The finding names the half and its braces, and what to write in its place.

**Where a `!…` takes nothing out** ([bug 1260](./1260-a-negated-glob-beside-another-in-only-import-from-takes-nothing-out.md), [bug 1223](./1223-depend-on-and-a-selection-by-not-import-from-read-a-negated-glob-beside-another-as-everything-else.md)), the glob that allows is read by each of its halves that is known, whatever the others are: it allows what each does by itself. So `{src/,lib/}**` beside `!src/infra/**` is told now, and was the pin of a limit. Of the `!…` all halves are to be known, and its braces are plain names between two slashes: with a star in them it is not proved what they name as they are written, and nothing is said.

"Selects nothing" is a finding still. That the braces hold a half that the diagnosis would match by another name than the rule reads does not keep them alive.

`globs_of_braces()` (`native/crates/eess-kernel-native/src/glob_syntax.rs`) is the one place that writes the globs out, with the limit in it, and a glob without braces is itself there.

### Decided against

- **The beginning alone.** `resideInFolder('{src/infra/**,src/old/**}')`, the plainest form, would stay a false green.
- **A finding for each such glob, and no answer.** It is red for globs that are right in every tool that expands braces, and the text to write in its place is the glob's own halves.

### Measured

Against 1.4.0, on 33 configurations of projects at hand, with globs made of their own folders and packages in twelve forms, 1,083 rules at each of four doors:

| the door           | rules that find more | of them green on 1.4.0 | rules that find less | of them green now |
| ------------------ | -------------------- | ---------------------- | -------------------- | ----------------- |
| `notImportFrom()`  | 281                  | 216                    | 0                    | 0                 |
| `onlyImportFrom()` | 0                    | 0                      | 281                  | 0                 |
| `resideInFolder()` | 628                  | 133                    | 0                    | 0                 |
| `resideInFile()`   | 335                  | 133                    | 0                    | 0                 |

No rule finds less than its halves by themselves. `{a/**,b/**}` in `resideInFolder()`, two folders of the project, found too few files in 115 of 139 rules.

Two runs of 1,500 made globs with halves of every beginning, in a made-up project, each beside its halves as globs of one step of `notImportFrom()`. Of the 2,557 without a `!`, 2,542 find and say the same, and 15 find a package more, by what the glob held for as written. In `resideInFolder()` and `resideInFile()`, 181 selections that were a finding on 1.4.0 find files now, and none is silent.

The rules at hand hold 25 globs with braces, in 246 files. Each half is a plain name or a file's ending, in the middle of the glob, and none changes.

**Time.** A glob is asked once as written and once for each half. One rule with 30 halves over 5,000 imports takes 80 ms where it took 37 (`{src/x/**,…}`), and 617 ms where it took 459 (`{**/x/**,…}`). The rules that two projects have, 295 tests in one and 8 packages in the other, take what they took: 28.1 s before and 26.6 s now, and 1.4 s before and 1.3 s now, the best of three.

## Verification

- [x] Red tests first, through the public door: `packages/ts/tests/braces-are-the-globs-they-make.test.ts`. 105 of its first 107 were red: each cause at each door that takes a path glob. The other two are controls.
- [x] The two sentences above are corrected.
- [x] No rule that said something is silent: of the 3,000 made globs in two selections, none that was a finding finds nothing and says nothing. Fifteen forms are in the test.
- [x] The pins of [bug 1279](./1279-a-ban-on-the-folder-events-is-red-for-node-events.md) on `{fs,**/events/**}` and two more are changed: `**/events/**` finds `import 'events'` by itself, and in braces now too.

Limits, each with its record: a half that names a folder that is not there is not told in a selection ([bug 1221](../1221-eess-ts-says-nothing-of-a-brace-with-one-half-that-names-nothing.md)), nor is a half that reads a folder's name as syntax ([bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md)). The other dialects read braces as before ([bug 1283](../1283-braces-that-open-with-two-stars-pass-over-the-folder-at-the-top.md)).

Deferred: eess-py, eess-md, eess-gherkin, eess-crossvalidate's `files()`, and eess-ts's `resolvers()` → [bug 1283](../1283-braces-that-open-with-two-stars-pass-over-the-folder-at-the-top.md)
