# Bug 1142: a slice or layer whose glob misreads a folder's name is empty, and says nothing

## Status

- **State:** Fixed — 2026-12-29, on the branch `fix-eess-ts-misread-globs-in-slices-and-presets`. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24) and on the branch of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md); the test red on that branch's engine, green with the fix.
- **Severity:** High — **false green**, in released code. A slice rule over two route groups, `(shop)` and `(staff)`, passes while one imports the other, when one of the two globs is written with the folder's real name. It is the pass over a forbidden import that [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) was graded for, by the way a layered project writes the rule.
- **Origin:** review · the enforcement review of pull request 519, 2026-12-29, its finding 1: the record of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) said "Rules over slices and layers were not looked at"
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/app/(shop)/home/page.tsx` imports a file of `src/app/(staff)`. One of the two globs is escaped, the other not:

| the rule                                                                                      | 1.0.7                   | the name escaped    |
| --------------------------------------------------------------------------------------------- | ----------------------- | ------------------- |
| `slices(p).assignedFrom({ shop, staff: 'src/app/(staff)/**' }).should().notDependOn('staff')` | **examined 1, found 0** | examined 2, found 2 |
| the same, `.beFreeOfCycles()`                                                                 | **examined 1, found 0** | examined 2          |
| `layeredArchitecture(p, { layers: { staff: 'src/app/(staff)/**', shop } })`                   | **examined 2, found 0** | examined 4, found 2 |
| `crossLayer(p).layer('shop', …).layer('staff', 'src/app/(staff)/**')…`                        | red: "matched 0 files"  | examined 6          |

Where every slice is empty the rule was red already ("Every slice in assignedFrom(...) is empty"), with advice for
other causes. One empty slice among live ones was said by nothing.

## Reproduction

The project of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s Reproduction, and this rule file:

```ts
import { project, slices } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
for (const staff of ['src/app/(staff)/**', 'src/app/\\(staff\\)/**']) {
  const found = slices(p)
    .assignedFrom({ shop: 'src/app/\\(shop\\)/**', staff })
    .should()
    .notDependOn('staff')
    .violations()
  console.log(staff, 'examined', found.examined, 'found', found.length)
}
export default []
```

## Root cause

`resolve_slices` and `judge_cross_layer` (`native/crates/eess-ts-native/src/eval_rest.rs`) give each slice the files its
glob matches, and a slice may hold none: that is allowed among live ones, since a layer may be planned before it has
code. Whether the glob could name the folder its author sees was asked of import globs and dead selectors alone.

## Fix

The same question, by the same function and property as [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md) (`Ground::misread_path`,
`native/crates/eess-ts-native/src/vacuity.rs`): a finding only where the glob, read literally, names a path that exists
and the glob as written does not match it.

- **A slice of `assignedFrom`**, and so a layer of `layeredArchitecture`: a finding of the rule's configuration that names
  the slice, the folder and the ways to write it. The live slices are still judged beside it, as they are beside globs
  that overlap.
- **A layer of `crossLayer`:** the same words, in place of "matched 0 files", whose cause it is.
- **One cause, one finding.** Where the misread slice leaves no slice with a file, "Every slice … is empty" is not said of
  it as well. A slice that is empty for another reason is still named there, by its own cause: once the misread one is
  mended it would be one empty slice among live ones, which nothing says. A slice of a folder that is gone keeps today's words, or silence among live ones.
- A slice has one glob, so where the pattern is meant the finding gives another form of it (`'src/@(a|b)/**'`), and not one
  glob for each path.

## Every place that takes a path glob

From the API description (`native/api/eess-ts.json`: each parameter that is a glob of a path, and each preset's option).
"Misread" is a glob written with a folder's real name; each row was run on 1.0.7 with the misread glob and the escaped one.

| the place                                                                                                                                                      | misread, on 1.0.7                          | now                                                                                                                                     |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------- |
| `resideInFolder`, `resideInFile`, `havePathMatching`, alone in a selection                                                                                     | red: can never match                       | red, with the escaped form ([bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md))    |
| the same under a rule of absence                                                                                                                               | **passed**                                 | red ([bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md))                           |
| one of several under `or(…)`, beside a live one                                                                                                                | **passed over its files** (3 of 5 modules) | red, says why ([bug 1126](./1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md)'s branch) |
| under `not(…)`, or behind `!`                                                                                                                                  | selects the folder too: judges more        | the same, the safe way                                                                                                                  |
| `should().resideInFolder` / `resideInFile`                                                                                                                     | red for files that are there               | the same, the safe way                                                                                                                  |
| `importFrom`, `notImportFrom`, `onlyImportFrom`, `onlyHaveTypeImportsFrom`, `dependOn`, `onlyBeImportedVia`, `mustNotDependOn`, `onlyDependOn`, `typeOnlyFrom` | **passed**, or red with no word of why     | red, says why ([bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md))                 |
| `slices().assignedFrom`                                                                                                                                        | **passed** beside a live slice             | red, says why                                                                                                                           |
| `slices().matching`                                                                                                                                            | red: resolved no slices                    | the same. Its prefix is searched as plain text, so an escaped name finds nothing; its advice, `*` for that level, works                 |
| `crossLayer().layer`                                                                                                                                           | red: matched 0 files                       | red, says why                                                                                                                           |
| `resolvers(p, glob)`                                                                                                                                           | red: can never match                       | the same                                                                                                                                |
| `schema(p, glob)`, `loadSchemaFromGlob(rootDir, glob)`                                                                                                         | throws: no files found                     | the same                                                                                                                                |
| `smells.….inFolder`, alone                                                                                                                                     | red                                        | red, says why ([bug 1126](./1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md)'s branch) |
| `smells.….inFolder`, beside a live one                                                                                                                         | **passed over its files** (3 of 5)         | red, says why ([bug 1126](./1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md)'s branch) |
| `smells.….ignorePaths`                                                                                                                                         | ignores nothing: judges more               | the same, the safe way                                                                                                                  |
| `layeredArchitecture`: `layers`                                                                                                                                | **passed** beside a live layer             | red, says why                                                                                                                           |
| — `shared`                                                                                                                                                     | allows nothing                             | red, says why ([bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md))                 |
| — `typeImportsAllowed`                                                                                                                                         | names a layer by its glob: as `layers`     | as `layers`                                                                                                                             |
| — `restrictedPackages`                                                                                                                                         | restricts the folder it allows             | the same, the safe way                                                                                                                  |
| `strictBoundaries`: `folders`, `shared`                                                                                                                        | red: discovery matched 0 subjects          | the same                                                                                                                                |
| `dataLayerIsolation`: `repositories`; `recommended`: `include`; `agentGuardrails`: `src`                                                                       | red: can never match                       | red, with the escaped form                                                                                                              |

Globs that eess makes itself of a real folder's name: `strictBoundaries` alone, in [bug 1143](./1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md). `eess-ts init` writes
the source folder of the tsconfig into the rule file it makes (`'**/src/**'`), where its author reads and edits it.

## The branches that decide, and what holds them

eess-ts's engine has no sabotage matrix. Each branch that decides in the fixes of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md), this one and
[bug 1143](./1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md) was broken on its own and the engine's tests run against it; with nothing broken all are green. 40 of 40 turn
a test red, the first of them named here.

| broken                                                             | red                                                                            |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------ |
| a level is never read as text                                      | `a_layer_whose_glob_misreads_a_folder_s_name_says_so_and_not_that_it_is_empty` |
| an escaped name is read with its escapes                           | `a_glob_that_escapes_a_name_is_never_misread`                                  |
| a name the glob matches as written is a miss                       | `a_path_the_glob_matches_as_written_is_not_missed`                             |
| a way to write it is offered unmatched                             | `each_way_to_write_a_glob_is_compiled_once`                                    |
| a glob with characters to misread is answered at once              | `a_level_no_regex_can_be_made_of_is_read_as_its_text`                          |
| a level matched as a glob counts as read as text                   | `a_path_the_glob_matches_as_a_glob_is_not_read_as_text`                        |
| the way to write a negated glob loses its bang                     | `a_negated_glob_is_read_by_the_pattern_it_leaves_out`                          |
| a misread path is not asked for                                    | `a_condition_s_glob_that_misreads_a_folder_s_name_fails_the_rule`              |
| a predicate is not asked                                           | `a_predicate_s_glob_that_misreads_a_folder_s_name_fails_the_rule`              |
| a predicate under and() or or() is not asked                       | `a_predicate_s_glob_that_misreads_a_folder_s_name_fails_the_rule`              |
| a way to write a glob is compiled again for each thing             | `each_way_to_write_a_glob_is_compiled_once`                                    |
| a slice is not asked                                               | `a_slice_whose_glob_misreads_a_folder_s_name_is_said`                          |
| a misread slice alone is told that it is empty too                 | `a_slice_whose_glob_misreads_a_folder_s_name_is_said`                          |
| a slice empty for another reason is not named beside a misread one | `a_slice_whose_glob_misreads_a_folder_s_name_is_said`                          |
| a layer is not asked                                               | `a_layer_whose_glob_misreads_a_folder_s_name_says_so_and_not_that_it_is_empty` |
| a condition of the caller is handed a misread layer                | `a_layer_whose_glob_misreads_a_folder_s_name_says_so_and_not_that_it_is_empty` |
| a folder that is misread is written as it is called                | `a_boundary_is_named_by_its_folder_and_written_as_a_glob_of_it`                |
| a folder that a glob reads as itself is escaped                    | `a_path_from_the_disk_is_written_as_a_glob_that_names_it`                      |
| the engine's preset writes the slices by the name as it is         | `strict_boundaries_writes_a_folder_s_name_as_a_glob_of_it`                     |
| the engine's preset writes the other rules by the name as it is    | `strict_boundaries_writes_a_folder_s_name_as_a_glob_of_it`                     |
| the discovery hands over the names as they are                     | `a_boundary_is_named_by_its_folder_and_written_as_a_glob_of_it`                |
| the discovery's slices are globs of the names as they are          | `a_boundary_is_named_by_its_folder_and_written_as_a_glob_of_it`                |
| a predicate under not() is not asked                               | `a_predicate_s_glob_that_misreads_a_folder_s_name_fails_the_rule`              |
| said again for each step that holds the text                       | `a_condition_s_glob_that_misreads_a_folder_s_name_fails_the_rule`              |
| asked of a query                                                   | `a_predicate_s_glob_that_misreads_a_folder_s_name_fails_the_rule`              |
| a path is named from the first project alone                       | `a_glob_is_misread_by_the_names_the_engine_reads_it_by`                        |
| a rule of absence is not admitted by what its selector misreads    | `a_dead_selector_that_misreads_a_folder_s_name_says_how_to_write_it`           |
| the dead-glob finding keeps the wildcard remedy                    | `a_dead_selector_that_misreads_a_folder_s_name_says_how_to_write_it`           |
| a selector does not ask the walk                                   | `an_import_s_glob_looks_at_one_place_on_disk_and_never_walks_it`               |
| an import glob does not look at its place                          | `an_import_s_glob_looks_at_one_place_on_disk_and_never_walks_it`               |
| a place that is a file is not seen                                 | `an_import_s_glob_looks_at_one_place_on_disk_and_never_walks_it`               |
| a place short of the misread level is looked at                    | `the_place_a_glob_names_is_looked_up_level_by_level`                           |
| an absolute glob is looked for under the project                   | `the_place_a_glob_names_is_looked_up_level_by_level`                           |
| a place is looked for past a level that is not there               | `a_layer_whose_glob_misreads_a_folder_s_name_says_so_and_not_that_it_is_empty` |
| a condition is not asked of the imports it judges                  | `a_glob_that_passes_over_an_import_by_its_specifier_names_that_import`         |
| a predicate is not asked of the imports                            | `a_glob_that_passes_over_an_import_by_its_specifier_names_that_import`         |
| a type-only import is asked where the step ignores those           | `a_glob_that_passes_over_an_import_by_its_specifier_names_that_import`         |
| a require is asked                                                 | `a_glob_that_passes_over_an_import_by_its_specifier_names_that_import`         |
| onlyHaveTypeImportsFrom is asked of a dynamic import               | `a_glob_that_passes_over_an_import_by_its_specifier_names_that_import`         |
| an import is not read by its specifier                             | `a_glob_that_passes_over_an_import_by_its_specifier_names_that_import`         |

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/core/a-slice-that-misreads-a-folders-name.test.ts`; 6 of its 8 cases red on the engine of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s branch, all green with the fix. The other two say what must not change.
- [x] The escaped form the finding gives finds the import, in the same test, for `assignedFrom` and `layeredArchitecture`.
- [x] A slice of a folder that is gone, and a group that is meant, are left alone; no cause is said twice.
- [x] The engine's own tests: `a_slice_whose_glob_misreads_a_folder_s_name_is_said`, `a_layer_whose_glob_misreads_a_folder_s_name_says_so_and_not_that_it_is_empty`.
- [x] Every place that takes a path glob is listed above, with what it does.
- [x] Each deciding branch is held by a test, listed above.
- [x] deferred: the two places of the table that still passed when this closed → [bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md), and fixed since with [bug 1126](./1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md).

Deferred: 1 — [bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md).
