# Bug 1205: an older kernel forced under a new dialect names the wrong remedy

## Status

- **State:** Draft. Reproduced on 2026-12-30 in Node, with eess-ts, eess-md, eess-mermaid and eess-gherkin of [plan 1203](../plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md) on the published kernel 1.2.0 (eess-ts by an override, as below; the others installed beside it); no red test yet, and nothing built.
- **Severity:** Low. It fails closed: each rule is a finding and the run ends with exit 1, so nothing passes. The reader is sent to a rule file that is right. It needs a kernel that the dialect's own range does not take, forced by an override.
- **Origin:** self-found · the review of [plan 1203](../plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md)
- **Reported:** 2026-12-30

## Symptom

A project holds the kernel back with `"overrides": { "@nielspeter/eess": "1.2.0" }` and takes a dialect that asks for a newer one. npm installs that and exits 0. Then `eess-ts check` says of every rule:

```text
x/y is misconfigured in this rule file, so its rules enforced nothing in this run: eess-native declined rule "x/y"
(dialect-not-in-this-binding): ""; this library carries eess, eess-ts, eess-md, eess-mermaid, …
Fix: Fix the call to x/y in this rule file. This is a fault in how the rule was configured, …
```

The rule file is right and the library does carry the dialect. Neither version is named, nor the package to update. `corpus()`, `diagram()` and `features()` are declined in the same words.

## Cause

Since [plan 1203](../plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md) a dialect hands the kernel an object, its name with its number, where an older kernel takes a text. That kernel writes the object into the request's `dialect`, and the engine finds no name there: hence the `""`.

Nothing in Node asks whether the two versions fit. Python does, as each dialect is imported (`fits`, in `packages/core/python/src/eess/_versions.py`): "eess-py 1.1.3 stands on eess <2, >=1.3.0, and eess 1.2.0 is installed: install the two together", as the review met it.

## Fix

- [ ] Say in Node what Python says: the dialect and its version, the kernel it takes, the one that is there, and what to install. It has to be the dialect that asks, since the older kernel is already released.
- [ ] A red test on a dialect beside a kernel its range does not take.
