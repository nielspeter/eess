# Bug 1052: a glob of a brace or a group of folders is looked for in every folder left out

## Status

- **State:** Draft. Measured by a review, not designed. Since the gate it was measured on was taken out ([bug 1055](1055-a-dead-glob-walks-every-folder-left-out-whatever-it-names.md)), every row of its table is red, the second among them: this record is what a gate that came back as that bug says would still leave red.
- **Severity:** Low. Never a pass that should fail: the rule is red where it could be green. It needs a folder the walk leaves out that holds more than 500,000 entries (a very large `node_modules`), and a rule of absence whose glob names its folders by a brace, a group or a `*`. The finding says what clears it: a glob that matches files eess-py reads, narrowed by another filter.
- **Origin:** review · the enforcement review of the second pull request of task 107 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its S1, 2026-12-27
- **Reported:** 2026-12-27

## Symptom

A `node_modules` past the bound that holds no Python at all, and the ratchet "`legacy.py` stays gone",
`modules(p).that().reside_in(glob).should().not_exist()`:

| glob                           | verdict                                                           |
| ------------------------------ | ----------------------------------------------------------------- |
| `**/legacy.py`                 | red, "it may match files in `node_modules` …": right, it may      |
| `app/**/legacy.py`             | green with the gate; red since it was taken out                   |
| `{app,lib}/**/legacy.py`       | red, the same finding: it cannot match under `node_modules`       |
| `@(app\|lib)/**/legacy.py`     | red                                                               |
| `!(node_modules)/**/legacy.py` | red: the glob that says "not there" in so many words              |
| `*/legacy.py`                  | red: it can match only `node_modules/legacy.py`, one listing away |

## Root cause

What decided whether a folder left out is walked for a dead glob (`globs::may_match_under`, asked before the walk until
the gate was taken out) answers that the glob may match
there for every glob that holds `{` or `(`, since a brace or a group may hold a `/` and its names cannot then be told
apart by splitting at `/`. That is the safe side for the walk and the wrong side for an author who narrows a glob with the
only forms that name two folders or leave one out. And a glob of fixed depth (`*/legacy.py`) is answered by reading that
many levels, where the walk reads the whole folder or gives up
([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) clause 6).

## Fix (not designed)

Read a brace's and a group's alternatives name by name where none holds a `/`; and read a folder left out only as deep as
the glob can reach where it holds no `**`. Each held against the glob's reader by the generated test that [bug 1055](1055-a-dead-glob-walks-every-folder-left-out-whatever-it-names.md) asks for; and a brace or a group is outside the
allowed list that bug sets, so this is decided with it or after it.

## Verification

- [ ] When fixed: the four red rows above that cannot match under the folder are green beside a folder past the bound, and the test that holds the gate against the reader passes with those forms answered "no".
