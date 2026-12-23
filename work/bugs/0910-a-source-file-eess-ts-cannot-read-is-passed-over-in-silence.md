# Bug 0910: a source file eess-ts cannot read is passed over in silence

## Status

- **State:** Draft — reproduced on eess-ts 1.0.5 from npm, 2026-12-23; no red test, not fixed.
- **Severity:** High — **false green**, and one the engine before 1.0 did not have for a file that may
  not be opened: every rule passes over such a file's code, and nothing says so. Uncommon in practice:
  a file the user of the run may not read, or a name that is not UTF-8. The name alone would be Low: of
  21,907 TypeScript files on one developer's machine (a search cut at 150 s), none had one.
- **Origin:** self-found · asked while fixing
  [bug 0812](./fixed/0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md), for a changed file whose
  name is not UTF-8; measured, it is any file that cannot be read, with `--changed` or without. A separate
  cause, so recorded here and not folded into that fix.
- **Reported:** 2026-12-23

## Symptom

A project with `src/good.ts` and one file that calls `eval`, and the rule
`functions(p).should().notContain(call('eval'))`:

| the file that calls `eval`                  | eess-ts 1.0.5               | stock 8595143           | `tsc`                   |
| ------------------------------------------- | --------------------------- | ----------------------- | ----------------------- |
| may not be read (`chmod 000`)               | **`✓ … 0 failing`, exit 0** | `EACCES`, named, exit 1 | `TS6053`, named, exit 2 |
| has a name that is not UTF-8 (`caf\xe9.ts`) | **`✓ … 0 failing`, exit 0** | the same pass, exit 0   | `TS6053`, named, exit 2 |

A tsconfig whose `files` names a file that is not there passes in the same way, in 1.0.5 and in stock.

**eess-md refuses both**: `corpus()` over a folder with such a document throws
`EACCES: permission denied, open '…/a.md'`, or `ENOENT: no such file or directory, open '…/bad�.md'`, so
the run fails and names the file. eess-ts should do what it does.

## Reproduction

The table's rows, with `{ "include": ["src"] }`. The name that is not UTF-8 is made with
`python3 -c "open(b'src/caf\xe9.ts','w')"`, on Linux: macOS refuses such a name.

## Root cause

`read_source` (`native/crates/eess-ts-native/src/reader.rs`) answers a file that cannot be read with
empty facts and `errors: 1`, and nothing reads `errors`. So the file is in the project with no function,
no class and no import, and every rule passes over it. A name that is not UTF-8 comes the same way: the
folder's listing decodes it with a U+FFFD for each byte that does not decode, and no file has that name.

A folder that may not be listed is skipped too (`walk` in `tsconfig.rs`); `tsc` skips it as well, so it
is left out of this record.

## Fix

Not decided. The likely shape is a refusal that names the file and the reason, as eess-md's, wherever a
rule reads a project that holds such a file: the error is known where the file is read and only has to be
kept. To settle: whether it is an `ArchConfigError` or a configuration finding
([ADR-009](../../adr/009-agent-first-failure-surfaces.md)), and whether a file `files` names and the disk
does not hold is refused with it.

A project that passes today can then fail, so its changeset says so.

## Verification

- [ ] Red test written first: a project with a file that may not be read, through the built CLI, fails
      and names the file. A test run as root can read any file, so it says so and does not pass by it.
- [ ] The same for a name that is not UTF-8, on Linux.
- [ ] The recorded cases that read a missing or unreadable file looked at, and each answer that changes
      decided under this record.
