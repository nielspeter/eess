# Bug 0930: an editable install outside the project's root is told to name a folder that is refused

## Status

- **State:** Draft
- **Severity:** Medium — the finding's own remedy is refused, and the refusal does not name the root it speaks of. It fails closed.
- **Origin:** self-found · the adopter's review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23
- **Scope:** eess-py, `resolve.rs` (`Decline::MetaPathFinder`, `Decline::PthImport`) and `project.rs` (`script_dirs`).

## Symptom

A package installed from a checkout beside the project by an import hook (setuptools' editable finder). Measured on 2026-12-23:

```
what `import absent` imports is not known: no folder holds `absent`, and the environment's own import finder (`…`) may
Fix: Install the package that provides it in this environment, or, where the finder serves it, install the project as a plain package or name the folder the finder serves in project(script_dirs=…).
```

With `script_dirs=["../outside"]`:

```
eess-native declined rule "…" (rule-kind-not-ported): project(script_dirs=…) names `../outside`, outside the project's root ``: the
walk reads only that root, so its scripts would never be examined; set the root to a folder that holds both
```

The root is written as nothing where it is the working directory, and `rule-kind-not-ported` is no reason of this refusal's.

## Root cause

The remedy does not ask whether the finder's folder lies under the root, and `Named::of` writes the root as its path from the working
directory, which is empty for the folder itself.

## Fix

Not built. The remedy says what can be done: where the folder may lie outside the root, a plain install alone, or a root that holds
both. The root is written as `.`. The refusal gets a reason of its own.

## Verification

- [ ] Red test written first: the remedy followed for a folder inside the root and for one outside it.
