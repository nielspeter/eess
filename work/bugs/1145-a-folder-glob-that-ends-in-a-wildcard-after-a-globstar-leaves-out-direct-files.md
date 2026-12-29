# Bug 1145: a folder glob that ends in a wildcard after a globstar leaves out direct files

## Status

- **State:** Draft. Measured on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24), 2026-12-29. No red test written.
- **Severity:** Medium — **false green**, in released code: `resideInFolder('src/core/http/**/*')` reads as every file under `src/core/http` and does not select the ones directly in it. Not High as [bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md) was: the closing `/*` names files, so the glob is written for `resideInFile`, which reads it right; the 329 distinct folder globs in the recorded cases, and this repository's own rules, docs and examples, hold none.
- **Origin:** self-found · the design of [bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

Over `src/core/root.ts`, `src/core/db/pool.ts`, `src/core/http/backend.ts`, `src/core/http/generated/client.ts` and
`src/core/text/trim.ts`:

| the glob                | `resideInFolder` selects    | `resideInFile` selects      |
| ----------------------- | --------------------------- | --------------------------- |
| `src/core/http/**/*`    | **client**                  | backend, client             |
| `src/core/**/*`         | pool, backend, client, trim | those and `root`            |
| `src/core/*/**/*`       | **client**                  | pool, backend, client, trim |
| `src/core/http/**/*.ts` | none, and the rule says so  | backend, client             |
| `src/core/*/**/**`      | **client**                  | pool, backend, client, trim |

It happens after a plain name too, where `src/core/http/**` is right.

## Root cause

`resideInFolder` is asked of the folder a file lies in. The closing `/*` asks for one level more than the folder the file is
directly in, so the file's own folder does not match.

## Fix

Not built, and a decision first. Holding the glob for the folder it names without its last level, as
[bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md) does for a closing `/**`, would make `src/core/*` and `src/core/**/*` read alike in part, and the
last level of such a glob is a pattern for file names (`*.ts`, `*.test.*`) more often than for folders. The other way is a
finding that gives `resideInFile` with the same glob, which selects what the text reads.

## Verification

- [ ] The decision is written here.
- [ ] Red test written first, through `rule.violations()`: a rule over `resideInFolder('src/core/http/**/*')` does not pass in silence over a file directly in `src/core/http`; red today.
