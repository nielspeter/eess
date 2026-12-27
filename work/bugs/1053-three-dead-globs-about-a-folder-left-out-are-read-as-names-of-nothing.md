# Bug 1053: three dead globs about a folder left out are read as names of what is not there

## Status

- **State:** Draft. Seen by a review, not reproduced here, not designed.
- **Severity:** Medium, to be measured: each is a rule of absence that is green where its glob is about Python the walk leaves out, which is the false pass that the selector fault exists to stop. Older than task 107: each was green before its pull requests too.
- **Origin:** review · the enforcement review of the second pull request of task 107 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its first small finding, 2026-12-27
- **Reported:** 2026-12-27

## Symptom

A rule of absence, `….that().reside_in(glob).….should().not_exist()`, green by each of these, where the folder holds Python:

| glob                                 | what it is about                                | why it is not seen                                                      |
| ------------------------------------ | ----------------------------------------------- | ----------------------------------------------------------------------- |
| `env`, `big`, `app/sub/node_modules` | a folder left out, named without `/**`          | "it names a folder" is asked of the folders of kept files only          |
| `l*/**`                              | a link to a folder, named through a wildcard    | a link is the fault only where the glob begins with its name as written |
| `env\lib\**`                         | a folder left out, with `\` between its folders | the separator fault is asked of kept files only                         |

## Root cause (by reading)

`globs::why_dead` asks three of its faults of what the walk kept, and names a link by comparing texts. A glob that would
be at fault for a kept folder is a name of what is not there for one left out.

## Fix (not designed)

Each fault asked of the folders left out as of the kept ones, through the glob's reader and never by comparing texts.

## Verification

- [ ] When fixed: each row above is red with a finding that names the folder, a recorded rule holds each, and each was red-first.
