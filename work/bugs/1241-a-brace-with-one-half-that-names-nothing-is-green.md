# Bug 1241: a brace with one half that names nothing is green

## Status

- **State:** Draft. Reproduced on eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13) and on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24). No red test is written. For eess-py it was a known residual of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42 ("a brace with one dead half (42)", in the notes of its task 35), which had no record of its own.
- **Severity:** Medium. **A false green**, in released code, in both dialects, and silent: the folder that is misspelt inside the braces is judged by no rule. No project is known to hold one. The Python guide recommends the braces (`docs/python.md:72`), since `reside_in` takes one glob.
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

[Bug 1131](./1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md) is the neighbour, in eess-ts alone: there the half
is a folder that is there and is misread (`{(staff),(admin)}`), here it is a folder that is not there. The direction of both is one: ask
each half by itself.

## Fix

Not designed; the direction only. A brace is as many globs as it has halves, and each is asked whether it matches a file, as each of two
globs is today; the finding names the half. To be decided:

- braces that mean "whichever there is": `**/*.{ts,tsx}` in a project with no `.tsx`, `src/{a,b}/{x,y}/**` where one of the four is
  not there. Asking halves of the last level, or halves with a `*` in them, would make right rules red. How many rules at hand write
  such a brace is to be measured first;
- whether it is a finding of the rule or a note beside a green run ([bug 1044](./1044-a-green-rule-of-absence-over-a-dead-glob-says-nothing-to-a-person.md) asks the like of a rule of absence).

## Verification

- [ ] The rules at hand are counted: which braces have a half that matches nothing, and which of them are right.
- [ ] Red tests written first, one for each dialect, through `rule.violations()`: the second and the fourth row of the table, and eess-ts's selection.
- [ ] `**/*.{ts,tsx}` over a project with no `.tsx` stays green.

Deferred: none
