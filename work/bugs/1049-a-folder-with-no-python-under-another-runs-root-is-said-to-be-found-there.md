# Bug 1049: a folder with no Python under another run's root is said to be found there

## Status

- **State:** Draft
- **Severity:** Low. Red either way: the rule is a finding of its target with or without it. What is wrong is the reason given, which sends the reader to another run of pytest for a module that run does not have.
- **Origin:** review · the second look of the enforcement review of pull request 472 (task 92 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), the second step of [spike 1048](../spikes/1048-how-a-declaration-that-an-import-is-missing-is-judged.md)), its small points
- **Reported:** 2026-12-27

## Symptom

Two runs of pytest, `a` and `b`. `b/gone/` holds a text file and no Python; nothing else has the name. A rule over `a`'s
files with `not_import(modules_named("gone"))`, not declared, says that only another run of pytest finds `gone`, and
names `b`. That run finds a folder that Python imports as a package holding nothing: no module is there to forbid.

Under one run the same folder is said as what it is: "the folder `gone` holds no Python".

## Cause

`Modules::held_elsewhere` asks the other runs' resolvers whether anything is found by the name, a folder with no Python
too. A declared target is asked past such folders since that step (`Modules::another_run_has`); the
words of a target that is not declared still read the older question.

## Choices, none taken

- Ask `held_elsewhere` past folders with no Python, and say the folder as one run says it, with the run that has it.
- Leave the words and add "which holds no Python" where that is all the other run has.

## Verification

A recorded rule of two runs over such a folder, and the crate's test of a name one run alone has
(`a_name_that_one_run_alone_has_is_the_rules_name`) with a folder of no Python beside it.
