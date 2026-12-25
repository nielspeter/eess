# Bug 0964: the reference evaluator reads only a part of what a glob may say

## Status

- **State:** Draft
- **Severity:** Low. No answer of eess-py's is wrong. The evaluator that its recorded answers come from finds nothing where a glob holds a character class or an extended group, so no case can hold one.
- **Origin:** self-found · the review of the first rule of [bug 0933](./fixed/0933-every-relative-import-of-a-module-that-sets-attributes-by-a-computed-name-is-not-known.md), whose own harness met it
- **Reported:** 2026-12-23

## Symptom

`modules(project()).that().reside_in(glob)` over a folder of eighteen modules:

| glob                          | the engine examines | the evaluator |
| ----------------------------- | ------------------- | ------------- |
| `src/app/[fh]*.py`            | 5                   | 0             |
| `src/app/[!f]*.py`            | 3                   | 0             |
| `src/app/@(fixed\|handed).py` | 2                   | 0             |
| `src/app/fixe?.py`            | 1                   | 1             |
| `src/app/{fixed,handed}.py`   | 2                   | 2             |

## Root cause

The engine reads a glob by the kernel's port of picomatch (`native/crates/eess-kernel-native/src/picomatch.rs`), as eess-ts does. The evaluator has a small reading of its own (`glob_regex`,
`native/conformance/record/py/rules.py`): `**`, `*`, `?` and `{a,b}`; it takes any other character for itself.

The engine is right on each, `[!f]*` too: to picomatch `[!f]` is a class of the two characters `!` and `f`, and `[^f]` is the one that leaves `f` out. The three it examines are the names
that begin with `f`.

## What would close it

Either the evaluator refuses a glob it does not read, so that a case with one is red as it is recorded and never empty; or it asks picomatch, the oracle of the kernel's own glob cases. The
first is a few lines.

## Verification

- [ ] A glob the evaluator does not read stops a recording, with the glob named
