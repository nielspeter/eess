# Bug 1241: a brace with one half that names nothing is green

## Status

- **State:** Fixed in eess-py — 2026-12-30, on the branch `a-dead-half-in-braces-is-said`: each half of a glob's braces is asked by itself, where a dead one passes something: in `reside_in`, and in `files(…)` that `not_import` forbids. eess-ts's half is [bug 1221](../1221-eess-ts-says-nothing-of-a-brace-with-one-half-that-names-nothing.md). Reproduced on eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13) and on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24). For eess-py it was a known residual of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42 ("a brace with one dead half (42)", in the notes of its task 35), which had no record of its own.
- **Severity:** Medium. **A false green**, in released code, in both dialects, and silent: the folder that is misspelt inside the braces is judged by no rule. No project is known to hold one. The Python guide recommends the braces, since `reside_in` takes one glob.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`app/domain/a.py` and `app/legacy/old.py` each import `app.infra.db`. In the Python dialect:

| the rule                                                                    | finds                                                    |
| --------------------------------------------------------------------------- | -------------------------------------------------------- |
| `reside_in("app/{domain,legacy}/**")` … `not_import(files("app/infra/**"))` | both files                                               |
| `reside_in("app/{domian,legacy}/**")` … the same                            | `old.py` alone, and no word of `domian`                  |
| `reside_in("app/legacy/**")` … `not_import(files("app/{infra,domain}/**"))` | `old.py`                                                 |
| the same with `files("app/{infar,domain}/**")`                              | **nothing: green**                                       |
| the same with `files("app/infar/**", "app/domain/**")`, two globs           | red: "`files("app/infar/**")` names no file: … misspelt" |

In eess-ts the selection does the same: `resideInFolder('src/{lgeacy,domain}/**')` passes over `src/legacy` and says nothing, where
`resideInFolder('src/lgeacy/**')` is a finding ("can never match anything in this project"). A forbidden glob of eess-ts's is not part of
this record: there braces make no difference.

What a green run does show is the count, where there is one: `eess check --format json` says the misspelt rule examined 2 files and
the right one 4.

## Root cause

Each engine asks of the glob as a whole whether it matches anything, and one half that does is an answer:

- eess-py: `matches_any(glob, …)` for a filter (`native/crates/eess-py-native/src/globs.rs:53`) and for a target
  (`native/crates/eess-py-native/src/globs.rs:171`);
- eess-ts: `dead_selectors` (`native/crates/eess-ts-native/src/vacuity.rs:1267`), over a tree in which the braces are one leaf.

[Bug 1131](../1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md) is the neighbour, in eess-ts alone: there the half
is a folder that is there and is misread (`{(staff),(admin)}`), here it is a folder that is not there. The direction of both is one: ask
each half by itself.

## What was counted

The rule files of the two real Python projects at hand, run on the released eess-py 1.1.2 with every request written down. One writes no
brace in 50 globs. The other builds its braces from the list of its members: 23 uses of 17 globs, with 206 halves. **None of the 206 is
dead**, so neither project turns red. A half planted as dead was seen as one by the same count.

## Fix

A brace is as many globs as it has halves, and each is asked whether it matches a file, as each of two globs is: in `reside_in`, and in
`files(…)` that `not_import` forbids. That each is asked was settled for the family by the review of the spike about a
target that names nothing. A half that matches none is a finding of the rule, which nothing suppresses:

```
this rule's "app/domian/**", from the braces of reside_in("app/{domian,legacy}/**"), matches no file, so it selects nothing —
no file under the project's root has such a path: a segment is misspelt, or names what is not there; near it is `app/domain`
```

It names the glob that the half makes, how the rule writes the whole, and the folders or files of a near name: at most a third of its letters
apart. What was decided:

- **Only where a dead half makes the rule judge less, or forbid less** (the review of the pull request). In `do_not_reside_in` and in the project's
  `ignore` a dead half leaves more files to judge, and in `files(…)` that `only_import` allows it allows less: `ignore=["{build,dist}/**"]` in a
  fresh checkout with no `dist/` hid nothing, and a release within one major turns red only what was wrongly green. A glob of which every half is
  dead is a finding in each of them, as before. Asking these halves too is for 2.0, with a dead target of eess-ts's.
- **Where a folder may be missing** in one of the projects that share a rule, the rule writes a group, `@(src|lib)/**`, whose names are not asked.
- **A half is asked with the other braces as they are.** Of `src/{a,b}/{x,y}/**` one is dead that is nowhere, and a pair that is not there is none.
  The braces in a half are asked where the half itself matches.
- **A file's ending is not asked**: `*.{py,pyi}` means whichever there is. That is a half that is a live one but for what follows its last dot.
- **An empty half is asked**, as the glob without the brace: `app/{,sub/}*.py` is `app/*.py` and `app/sub/*.py`.
- **No list of names is no brace**: a range (`{1..3}`), an escaped brace, a brace in a class or in a group, one that a `+` repeats.
- **Every half dead is one finding**, the one there was.
- **A rule of absence and one that ends in `.expect_empty()`** are told what they are told of a whole glob: nothing of a half that names what is not
  there ([bug 1044](../1044-a-green-rule-of-absence-over-a-dead-glob-says-nothing-to-a-person.md),
  [bug 1242](../1242-expect-empty-over-a-misspelt-folder-is-silent-in-eess-py-and-red-in-eess-ts.md)). A half at fault, as a folder's name without
  `/**`, reds a rule of absence that examined nothing.
- **A half that may match in a folder that cannot be read** is not told in a selector: that it matches nothing is not known. In
  `files(…)` it is told, as a whole glob is.
- **What to do** is said to the end: "Correct it, or take it out of the braces; where one name is left, write that name without braces", for
  `app/{legacy}/**` is a folder named `{legacy}`. Each remedy is applied, and the finding is gone.

**Known limits.**

- **A rule that ends in `.expect_non_empty()` can pass on what it meant to leave out.** `functions(p).that().do_not_reside_in("app/{lgeacy,domain}/**").should().expect_non_empty()`
  passes on a function in `app/legacy` alone, where the right spelling is red; and so with `project(ignore=["app/{lgeacy,domain}/**"])`. It is the one
  form found in which a half that is not told makes a pass wrong. For 2.0 as well.
- **The halves of a group are not asked**, `app/@(domian|legacy)/**`. `docs/python.md` says so.
- **A comma in a class inside braces is taken for one that parts them**: `app/{a[,],db}.py` is split in three, where the matcher reads two. `halves`
  (`native/crates/eess-kernel-native/src/glob_syntax.rs`) steps over `{` and `(` and not over `[`. No rule at hand writes one.
- A slip in a name of three letters whose two letters changed places (`sbu`) is told with no near name.

The question of the text is the kernel's (`dead_halves` in `native/crates/eess-kernel-native/src/glob_syntax.rs`), so that eess-ts can ask it too.

## Verification

- [x] The rules at hand are counted (above).
- [x] Red first, through `rule.check()` on the released eess-py 1.1.2: `packages/py/tests/test_dead_globs.py`, `test_a_place_in_braces_that_matches_no_file_is_red_whatever_the_others_match`, for each of the two places where a half is asked; `test_a_place_in_braces_that_can_make_no_import_pass_is_not_told` holds the others. eess-ts's is [bug 1221](../1221-eess-ts-says-nothing-of-a-brace-with-one-half-that-names-nothing.md)'s.
- [x] Recorded by the reference evaluator on CPython 3.12 to 3.15, which finds the halves by code of its own: the 48 rules of `native/conformance/cases/py-rules/braces`, and two of `native/conformance/cases/py-rules/unread`, for a half that holds only Python that is not read, each with a verdict written by hand. One rule of the set `remedies` forbade `{.gen,web}/tool*.py`, of which the walk leaves `.gen` out, and is told so now; it asks the same of a group, `@(.gen|web)/tool*.py`. No other recorded answer moves.
- [x] `*.{py,pyi}` over a project with no `.pyi` stays green, and so do the guide's own examples: `test_braces_of_which_each_place_matches_a_file_are_green`.
- [x] 40 sabotage rows, each red: `braces: …` and `near: …`.

Deferred: eess-ts's half → [bug 1221](../1221-eess-ts-says-nothing-of-a-brace-with-one-half-that-names-nothing.md)
