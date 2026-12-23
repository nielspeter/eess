# Bug 0944: a project held through `_project` leaves out a file ts-morph did not find

## Status

- **State:** Draft — reproduced on eess-ts 1.0.5's engine, 2026-12-23; no red test, not fixed.
- **Severity:** Medium — **false green**, only where the caller read `project()`'s `_project`, which is
  marked internal, over a project with such a file.
- **Origin:** self-found · measured while fixing
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md): another door
  with another cause.
- **Reported:** 2026-12-23

## Symptom

Once a caller has read `project('tsconfig.json')._project`, rules over that project judge the files of the
ts-morph project it was handed. ts-morph leaves out, and says nothing of, a file it does not find:

| a file of the tsconfig                      | `_project.getSourceFiles()` | the rule after it, over the file's `eval` |
| ------------------------------------------- | --------------------------- | ----------------------------------------- |
| has a name that is not UTF-8 (`caf\xe9.ts`) | the other files, no error   | **0 violations**                          |
| is named by `files` and is not there        | the other files, no error   | **0 violations** (the file has no code)   |
| may not be read (`chmod 000`)               | throws `EACCES`, named      | not reached by a script that stops there  |

Without `_project`, each of the three refuses the project since
[bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md).

## Reproduction

A project with `{ "include": ["src"] }` and a file `src/caf\xe9.ts` that calls `eval` (on Linux); then
`p._project.getSourceFiles()` and
`functions(p).should().notContain(call('eval')).violations()`.

## Root cause

The files of a held project are what ts-morph lists, sent by the host (`native/crates/eess-ts-native/src/held.rs`).
The engine never lists the tsconfig's own files there, so it does not know one is missing.

## Fix

Not decided. A caller may remove a file from the project it holds on purpose, so the engine cannot refuse
because the two lists differ. It could be told only where eess-ts itself makes the ts-morph project
(`tsMorphProject`), before the caller has it.

## Verification

- [ ] Red test written first: the rule after `_project`, over a project with a name that is not UTF-8.
