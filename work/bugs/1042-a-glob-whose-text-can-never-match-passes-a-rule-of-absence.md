# Bug 1042: a glob whose text can never match passes a rule of absence

## Status

- **State:** Draft
- **Severity:** Medium. A false green of the family's, not of one dialect: a rule of absence over such a glob examines nothing and passes with `declaredEmpty`, whatever the code holds. It needs a glob written in one of the ways below, each of which reads as a slip of the hand.
- **Origin:** review · the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its should-fix 3
- **Reported:** 2026-12-26

## Symptom

Each of these under `.should().not_exist()`, over a project whose `app/domain/model.py` holds what the rule forbids, is
green, `examined: 0`, `declaredEmpty: true` (measured through `rule.check()` on eess-py; eess-ts and eess-md pass their own
forms of the same texts):

| the glob                   | why it can never match                    |
| -------------------------- | ----------------------------------------- |
| `""`                       | no path is empty                          |
| `**/` and `app/domain/**/` | a path of a file ends in no `/`           |
| `app//domain/**`           | no path holds an empty segment            |
| `app/domain/** `           | a trailing space is part of the last name |
| `~/app/**`                 | no shell expands the `~`                  |

## Root cause

The kernel's list of what a glob's text alone settles (`repo_relative_text_problem`,
`native/crates/eess-kernel-native/src/glob_syntax.rs`) is three texts: a leading `/`, a `../`, a `./` after the first.
Every dialect that asks it (eess-md's selector fault, eess-py's dead glob) says "a path that is not there" of any other, and
a rule of absence over a path that is not there passes by design
([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) clause 3).

## Fix

Not built, and the kernel's to build once for the family: the list learns these texts, each with what to write where that is
one thing (the trailing `/` and space taken off, the doubled `/` made one). The recorded answers of stock are of a glob
that selects nothing and a rule that passes, so each is a decided answer.

## Verification

- [ ] Each text above is a selector fault of a rule of absence in eess-md and eess-py, and a dead glob in its words for a rule that asserts something.
