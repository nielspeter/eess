# Bug 1258: an import whose path has thirty thousand parts ends the process

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0) and on today's engine, Node 24, Linux x64. No red test is written.
- **Severity:** Low. No one writes such a name. The run ends with `SIGSEGV`, so it is no false green. But input that a user can write must never end the process.
- **Origin:** the review of [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md)'s fix, 2026-12-30: a star pattern in `exports` that makes such a path of a short name
- **Reported:** 2026-12-30

## Symptom

`import { x } from 'p/a/a/…/b'`. With 16,000 parts the import has no path, as it should. With 31,000 the process ends. It needs no `exports`:

| 31,000 parts             | `nodenext`, an ES module | `bundler` |
| ------------------------ | ------------------------ | --------- |
| a package with `exports` | `SIGSEGV`                | `SIGSEGV` |
| a package with none      | `SIGSEGV`                | `SIGSEGV` |
| a relative name          | no path                  | `SIGSEGV` |

One part of 62,000 letters has no path, as it should. So it is the number of folders.

## Root cause

Not looked for. A relative name from an ES module is the one form that does not ask the resolver, so its walk over the folders of a path is the first place to look: a call for each parent.

## Fix

Not designed. A name that no file system holds could be given no path before the resolver is asked: a path is 4,096 bytes at most on Linux.

## Verification

- [ ] Red test written first, in a process of its own.
