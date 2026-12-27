# Bug 0910: a source file eess-ts cannot read is passed over in silence

## Status

- **State:** Fixed — 2026-12-23, on `eess-ts-bugs-0812-0905-0638`: a project that holds a source
  file which cannot be read is refused, by the file, the system's reason and a remedy.
- **Severity:** High — **false green**, and one the engine before 1.0 did not have for a file that may
  not be opened: every rule passes over such a file's code, and nothing says so. Uncommon in practice:
  a file the user of the run may not read, or a name that is not UTF-8. The name alone would be Low: of
  21,907 TypeScript files on one developer's machine (a search cut at 150 s), none had one.
- **Origin:** self-found · asked while fixing
  [bug 0812](./0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md), for a changed file whose
  name is not UTF-8; measured, it is any file that cannot be read, with `--changed` or without. A separate
  cause, so recorded here and not folded into that fix.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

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

- **The project is refused, by the way that was there.** `load_through` (`native/crates/eess-ts-native/src/project.rs`)
  already refuses a project it cannot follow, and every door throws that refusal as an `ArchConfigError`;
  the command line reports it as a configuration finding, which no waiver, no baseline and no `--changed`
  drops. An unread file is one more reason for it (`project/unread.rs`). eess-md does the same:
  `corpus()` throws ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)).
- **What it says:** the tsconfig that takes the file in, the file, the system's reason in Node's words
  (`EACCES: permission denied, open '…'`), how many more there are, and a `Fix:` line for the case: no
  permission, a name that is not UTF-8, a name `files` gives that is not there or is a folder, a file that
  went between the listing and the read, anything else the system says. The command line shows that line
  as the finding's `Fix:`, where a refusal's was "Fix the call to … in this rule file", which would have
  cured nothing here.
- **Its reason has a name of its own**, `source-file-not-read`, one more in the closed list of
  [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5. The
  first commit left it under `rule-kind-not-ported`, with "No JavaScript engine answers in its place", which
  sends a reader to the wrong cause; review found it.
- **Which files.** Every one a tsconfig takes in by `files` or `include`: `tsc` fails on each (`TS6053`), also
  under `noCheck`, `skipLibCheck`, `noResolve` and JavaScript it does not check (nine projects, nine
  failures), and a missing name or a folder in `files` with it. Of the 2,525 tsconfigs on one developer's
  machine, 60 name files, and none names one that is not there. And every file that is only reached, if it
  is there and the project holds it: [bug 0945](./0945-a-file-only-an-import-reaches-is-passed-over-when-it-cannot-be-read.md),
  in a commit of its own, by the table below.
- **Two things `tsc` accepts are read as it does**, or this fix would have turned them red: a name in
  `files` with no extension is the file with `.ts`, `.tsx` or `.d.ts` added, and an entry that is neither a
  file nor a folder (a socket, a named pipe) is passed over. A named pipe used to hang the run.
- **A file that goes between the listing and the read** refuses that run, and the next lists the files anew.

### A file no tsconfig takes in

Seventeen projects, each with one such file of mode 000 (or an import of nothing). Stock's refusals follow no
other line than "it opened the file"; this fix's line is whether the project holds it, so that a rule can be
asked of it.

| the file, and how it is reached                                        | the project holds it | stock 8595143 | now         |
| ---------------------------------------------------------------------- | -------------------- | ------------- | ----------- |
| `.ts`, by an import, by three imports, by `import()`, by a type import | yes                  | refused       | refused     |
| `.d.ts`, by an import, by `/// <reference path>`, by a type root       | yes                  | refused       | refused     |
| `.json`, by an import, with `resolveJsonModule` or without it          | yes                  | refused       | refused     |
| `.js`, by an import, without `allowJs`                                 | no                   | passed over   | the same    |
| none: an import of a file that is not there, used or not               | no                   | passed over   | the same    |
| a package's `.d.ts`, by its `types` or by another of its files         | no                   | refused       | passed over |
| a package's `.ts` as its `main`, and its `package.json`                | no                   | refused       | passed over |
| an `@types` package TypeScript takes in by itself                      | no                   | refused       | passed over |
| a package's `.js`, under `allowJs`                                     | no                   | passed over   | the same    |

### Limits

- **A package's file in `node_modules`**, the table's three rows:
  [bug 0952](../0952-a-package-file-that-cannot-be-read-changes-resolution-in-silence.md).
- **A folder that cannot be listed**, whose files eess never learns of:
  [bug 0951](../0951-eess-ts-passes-over-a-folder-under-include-that-cannot-be-read.md) here, and
  [bug 0950](../0950-eess-md-passes-over-a-folder-that-cannot-be-read.md) in eess-md.
- **A folder that may not be entered**, which only an import or a reference leads into:
  [bug 0959](../0959-an-import-into-a-folder-that-may-not-be-entered-is-an-import-of-nothing.md).
- **A file saved as UTF-16**, which can be read and is read as noise:
  [bug 0957](../0957-a-source-file-saved-as-utf-16-is-passed-over-in-silence.md).
- **A project the caller holds through `_project`**, whose files are ts-morph's own list:
  [bug 0944](../0944-a-project-held-through-project-leaves-out-a-file-ts-morph-did-not-find.md).
- **A refused project is read again for each rule**, as every refused project is. Over 3,450 files 40 rules took
  61 s to fail, and 5 s where every file can be read. A project that is not refused costs what it did. Recorded as
  [bug 0958](../0958-a-refused-project-is-read-again-for-each-rule.md).

## Verification

- [x] Red test written first: a project with a file that may not be read, through the built CLI, fails
      and names the file (`packages/ts/tests/cli/a-source-file-that-cannot-be-read.test.ts`, with every
      other door). Red on 1.0.5's engine, ten of its eleven tests, green after. As root, who can read any
      file, those tests are skipped and say so.
- [x] After review, the doors that had no test, each red on 1.0.5's engine: `doctor`, `--changed` with nothing
      changed, `workspace()` with the file in its second tsconfig, a folder and a link to itself in `files`, and
      eess-crossvalidate's `diagramMatchesCode` and `adrCitationsResolve` over a file with mode 000. In CI a test
      fails where the suite runs as root, which would skip most of these.
- [x] The same for a name that is not UTF-8, on Linux; skipped where the file system takes no such name.
- [x] The recorded cases looked at: none has a source file that cannot be read or a name in `files` not
      there, and no recorded answer changed.
- [x] What `tsc` accepts stays green, each compared with `tsc`: a link that leads nowhere or to itself, a
      folder named `x.ts`, a socket, a named pipe, an excluded file and one no file reaches.

Deferred: [bug 0944](../0944-a-project-held-through-project-leaves-out-a-file-ts-morph-did-not-find.md),
[bug 0950](../0950-eess-md-passes-over-a-folder-that-cannot-be-read.md),
[bug 0951](../0951-eess-ts-passes-over-a-folder-under-include-that-cannot-be-read.md),
[bug 0952](../0952-a-package-file-that-cannot-be-read-changes-resolution-in-silence.md),
[bug 0957](../0957-a-source-file-saved-as-utf-16-is-passed-over-in-silence.md),
[bug 0958](../0958-a-refused-project-is-read-again-for-each-rule.md) and
[bug 0959](../0959-an-import-into-a-folder-that-may-not-be-entered-is-an-import-of-nothing.md), the limits above.
