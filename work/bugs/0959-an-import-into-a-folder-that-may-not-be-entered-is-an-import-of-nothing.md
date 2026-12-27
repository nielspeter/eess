# Bug 0959: an import into a folder that may not be entered is an import of nothing

## Status

- **State:** Draft — reproduced on this branch's engine, 2026-12-23; no red test, not fixed.
- **Severity:** Medium — **false green**: a file of the project is not judged, and nothing says so. Not High: it is
  uncommon, the engine before 1.0 did the same in all but one of the forms, and `tsc` fails in most of them.
- **Origin:** review of [bug 0945](./fixed/0945-a-file-only-an-import-reaches-is-passed-over-when-it-cannot-be-read.md),
  whose fix refuses a project for a file that is there and cannot be read. Here the file cannot be seen to be
  there. Beside [bug 0951](./0951-eess-ts-passes-over-a-folder-under-include-that-cannot-be-read.md), a folder
  the tsconfig takes in.
- **Reported:** 2026-12-23

## Symptom

The tsconfig is `{ "include": ["src"] }`, `lib/bad.ts` calls `eval`, the rule is
`functions(p).should().notContain(call('eval'))`, and `src/uses.ts` leads to the file. With `lib` as it should be,
eess-ts and stock report the call in each row. With `lib` of mode 000:

| how `src/uses.ts` leads to it                   | eess-ts                     | stock 8595143           | `tsc`            |
| ----------------------------------------------- | --------------------------- | ----------------------- | ---------------- |
| `import { bad } from '../lib/bad.js'`, used     | **`✓ … 0 failing`, exit 0** | the same pass, exit 0   | `TS2307`, exit 2 |
| the same, under `// @ts-ignore`                 | **`✓ … 0 failing`, exit 0** | the same pass, exit 0   | exit 0           |
| `import '../lib/bad.js'`                        | **`✓ … 0 failing`, exit 0** | the same pass, exit 0   | exit 0           |
| `import { bad } from '@lib/bad.js'`, by `paths` | **`✓ … 0 failing`, exit 0** | the same pass, exit 0   | `TS2307`, exit 2 |
| `/// <reference path="../lib/bad.ts" />`        | **`✓ … 0 failing`, exit 0** | `EACCES`, named, exit 1 | `TS6053`, exit 2 |

## Reproduction

A row of the table, `chmod 000 lib` before the run and `chmod 755 lib` after it. Not as root, who enters any
folder.

## Root cause

What the system says of a path in such a folder is `EACCES`, which is not `ENOENT`: whether the file is there is
not known. Two places read both as "no such file":

- the module resolver (`oxc_resolver`, a dependency), which asks for each candidate path and answers that the
  import resolves to nothing. That covers the first four rows;
- `referenced_file` (`native/crates/eess-ts-native/src/project.rs`), for the reference.

## Fix

Not decided. That it is not known is no pass
([ADR-009](../../adr/009-agent-first-failure-surfaces.md)), so the project is to be refused, as
[bug 0945](./fixed/0945-a-file-only-an-import-reaches-is-passed-over-when-it-cannot-be-read.md) refuses it for a file
it sees. It is more than a line there:

- the resolver does not hand back why it found nothing. For a relative import the path can be asked for once
  more; for `paths` and `baseUrl` the candidates are the resolver's. The door every probe goes through
  (`native/crates/eess-ts-native/src/disk.rs`) sees each `EACCES`, but not for which import;
- the refusal's words say that the project holds the file, and here only that an import leads into the folder;
- an import that names no source file (`./x.css`), and one into `node_modules`
  ([bug 0952](./0952-a-package-file-that-cannot-be-read-changes-resolution-in-silence.md)), must stay as they are.

## Verification

- [ ] Red test written first, through the built CLI: each row of the table. As root it says so and does not
      pass by it.
- [ ] An import of a file that is not there, in a folder that may be entered, stays green.
