# [Spike 0714](./0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md): what a project's file list depends on, and what checking it costs

Run 2026-12-14, time-boxed to an hour (it used about 12 minutes of wall clock, builds included), on
`bugs/after-1.0.1` at d4297091. It decides the open design of
[bug 0705](../bugs/fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md): eess-ts's
`project(tsconfig).getSourceFiles()` reads the project again on every call (`Link::listed`,
`native/crates/eess-ts-native/src/serve.rs:572`), and the first fix, the list kept on the host until
`resetProjectCache()`, was withdrawn because a rule and its caller then listed different files. The
record's proposal: keep the list in the engine with a fingerprint of everything it was read from,
checked on each call. The questions: what the list depends on, whether the engine can record all of
it, what checking it costs, whether something cheaper is as correct, and whether it keeps a rule's
list and its caller's equal. No source changed: the prototypes lived in a worktree of this spike's own
and are not committed.

## Method

- **Inputs.** One read of `packages/ts/tsconfig.json` traced with `strace -ff -e trace=%file` (a Rust
  example calling `tsconfig::read` and `project::load`, three reads), every path the process stat'd,
  opened, listed or followed a link through, kept or not found; and the loading code read for every
  call that touches the disk.
- **Costs.** The same example timed each part of a read three times: the tsconfig read (its `extends`
  chain and include walk), the project read, a `stat` of each listed file, of each walked folder, and
  of each path the trace recorded.
- **Prototype.** `Link::listed` kept its answer with a stamp (kind, size, time of change, change time,
  inode, or absence) of each listed file and, from a file, each path the trace recorded, checked on each
  call and read again on any change. This measures what a complete fingerprint costs to check; the trace
  stands in for a recorder the engine does not have (finding 2). Timed with the reproduction of
  [bug 0705](../bugs/fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md), four calls a run, three runs.
- **Cases.** A fixture (`include: ["src"]`, `src/a.ts` importing `../lib/b` and `../lib/e`, the latter
  found as `lib/e/index.ts`), each case on a fresh copy: the caller's list, a rule's list (a
  `defineCondition` over `modules(p)` reading `getProject().getSourceFiles()`), the change, both again,
  and a fresh process's list as the oracle. Compared on 1.0.1 (the engine's cache switched off), on a
  fingerprint of the listed files alone, and on the traced fingerprint.

Linux x64, Node 24, 12 threads, the `binding-quick` and `quick` profiles.

## Measured

### What a call costs (`packages/ts`, 773 files)

| build                                 | call 1            | calls 2 to 4  |
| ------------------------------------- | ----------------- | ------------- |
| 1.0.1, run 1                          | 167.3 ms          | 152 to 165 ms |
| 1.0.1, run 2                          | 154.7 ms          | 161 to 179 ms |
| 1.0.1, run 3                          | 147.1 ms          | 161 to 187 ms |
| listed files' stamps only (773 paths) | 147.5 to 159.3 ms | 0.7 to 1.1 ms |
| the traced fingerprint (2,625 paths)  | 146.6 to 148.3 ms | 1.6 to 2.6 ms |

The first call reads the project as 1.0.1 does. eess-ts 0.16.0 took 0.4 to 1.3 ms a call
([bug 0705](../bugs/fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md)).

### Where a read's time goes (the Rust example, three runs)

| part                                                                     | 12 threads      | 1 thread       |
| ------------------------------------------------------------------------ | --------------- | -------------- |
| tsconfig read: `extends` chain and include walk (719 files, 215 folders) | 9.6 to 10.6 ms  | 9.6 to 12.0 ms |
| project read (773 files, 4.2 MB of text)                                 | 40.6 to 45.0 ms | 199 to 218 ms  |
| `stat` of the 773 listed files                                           | 0.65 to 0.73 ms | —              |
| `stat` of the 215 walked folders                                         | 0.14 to 0.16 ms | —              |
| `stat` of the 1,852 traced paths                                         | 1.15 to 1.26 ms | —              |

The traced Node process ran nine threads in all, so a host call reads on fewer than the example's twelve: it sits between the two columns (147 to 187 ms).

### What one read touches (the trace)

Per read: 6,875 opens, 3,191 stats and 2,838 `readlink`s (a real path is resolved one component at a
time). 1,852 distinct paths: 1,247 found and 605 not found. By kind: 966 elsewhere (source files, folders, and probes beside them that found nothing), 457
under `node_modules`, 216 `package.json` files outside `node_modules` (every folder a resolution
climbs), 155 under a package's `dist/`, 58 `tsconfig.json` files.

### What a kept read weighs (`examples/project_memory.rs`, three runs)

Keeping the engine's read of `packages/ts`: +36 to +37 MB of RSS (8.9 to 9.2 bytes per byte of text).
The list and the fingerprint, estimated from the paths' lengths: about 0.4 MB.

### Does the list follow the disk?

The caller's list after the change, against a fresh process's (✓ equal, ✗ stale); the rule's list
equalled the caller's in every cell:

| change                                                            | 1.0.1 | listed files' stamps | traced fingerprint |
| ----------------------------------------------------------------- | ----- | -------------------- | ------------------ |
| 1. a file added under `include`                                   | ✓     | ✗                    | ✓                  |
| 2. a listed file deleted                                          | ✓     | ✓                    | ✓                  |
| 3. a file edited to import a new file outside `include`           | ✓     | ✓                    | ✓                  |
| 4. `lib/e.ts` created beside the `lib/e/index.ts` an import found | ✗     | ✗                    | ✗                  |
| 4, with no rule run before the change                             | —     | ✗                    | ✓                  |

## Findings

1. **A list depends on more than its files and its folders.** Its inputs, and how a change to each is
   seen:
   - the tsconfig chain: each file `extends` reads, including one found by a package name through
     `node_modules` (`tsconfig.rs` reads and probes them) — their stamps, and the absence of each probe
     that found nothing;
   - the include walk: each folder it lists (`walk`, `tsconfig.rs:480`) — the folder's time of change,
     which an entry added, removed or renamed moves;
   - each listed file's text (its imports, reference directives and JSDoc imports) — its stamp;
   - module resolution: every path probed, found or not, each `package.json` read on the way up and in
     `node_modules` (`exports`, `types`, `typesVersions`, `imports`), each link followed — the stamp
     of each found path, through its link, and the absence of each one not found;
   - the automatic type directives: each `@types` folder listed and each package's manifest
     (`project/type_directives.rs`) — the folders' times and the manifests' stamps.

   **Measured on this repository**: building the workspace (`npm run build`) changed `packages/ts`'s
   list from 720 files to 773 — 53 declaration files under `packages/*/dist/`, found by bare imports of
   the family's packages — with no listed file and no walked folder changed. A fingerprint of files
   and folders hands back 720 there: a stale list.

2. **Not every read goes through one place.** The resolver reads through one `FileSystem`
   (`Disk`, `native/crates/eess-ts-native/src/project.rs:213`), but about thirty calls reach the disk
   directly: `Path::is_file`, `exists`, `is_dir`, `std::fs::read_dir`, `read_to_string` and
   `canonicalize` in `project.rs` (seven), `project/type_directives.rs` (twelve), `tsconfig.rs` (eight)
   and `reader.rs` (four). A recorder must be the one door of all of them, or it misses an input.
3. **Two process-wide caches outlive a read.** `types_only()`
   (`native/crates/eess-ts-native/src/project.rs:199`) keeps a resolver, and with it oxc_resolver's
   cache of paths and manifests, for the life of the process: a read that finds its answer there
   touches no disk, so a recorder records nothing for it, and a manifest changed since is answered
   from the cache. `is_module_file` (`project.rs:371`) keeps whether a file is a module by its path
   alone; it decides edges, not the list (read, not measured).
4. **The rule's read already goes stale (1.0.1, case 4).** The shared read (`shared_of`,
   `native/crates/eess-ts-native/src/loading.rs:108`) is handed out again while some link holds it, its tsconfigs read the same and its listed files keep their stamps. Once a rule has run, a change only resolution sees
   (case 4) leaves both the rule and the caller on the old read; a fresh process lists `lib/e.ts`.
   That is a defect of 1.0.1 apart from
   [bug 0705](../bugs/fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md), and it
   blocks this fix: the prototype's own fingerprint saw case 4 (last row) and read again, and the read
   it got back was the registry's stale one. A kept list can agree with a rule only if both are judged
   fresh by the same test.
5. **A complete check costs about 2 ms.** 2,625 stamps, checked on each call: 1.6 to 2.6 ms where
   1.0.1 takes 147 to 187 ms. A stamp is a `stat`; nothing is read or parsed.
6. **Nothing cheaper is complete.** Folders' times and files' stamps cost about 1 ms and miss cases 1
   and 4 and the build's 53 files (finding 1). Keeping the engine's read costs 36 MB for this project
   and needs the same fingerprint to know it is stale, so it saves the list nothing. Re-walking the include on each call, as the registry does (10 ms), adds case 1 and nothing more.
7. **The fingerprint keeps a rule and its caller equal in the three cases that broke the withdrawn
   fix**, and with a fresh process, because both lists come from the engine's `listed` and are checked
   by one test. Case 4 agrees only once the shared read uses that test too (finding 4).

## Recommended

Keep the list in the engine, beside the shared read in `loading.rs`'s registry, with a fingerprint
recorded while the project is read: every path the read touched, each with its stamp (kind, size,
time of change, change time, inode) or its absence, and each folder it listed with its time of change.
Check it on each call. On any change, read the project again. The same fingerprint decides whether
the shared read may be handed to a rule (`shared_of`, `held_read`), so a rule and its caller agree by
construction. A path changed within two seconds of the read is not trusted, and the next call reads
again ([bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md)'s
rule, git's "racily clean"). The kept lists are bounded by count, like the registry's slots.

Two things must hold before the fingerprint can be called complete, and both belong to the fix:

- every disk read of a project's read goes through one recorder (finding 2). Clippy's
  `disallowed-methods` should refuse `std::fs` and `Path`'s disk calls in the loading modules, so a
  new call cannot go round it;
- no disk cache outlives one read (finding 3): `types_only()`'s resolver is built per read, or
  cleared per read.

Built as two pieces, each about an hour: (1) the one recorder and the lint, with no change in
behaviour (the recorded cases unchanged); (2) the fingerprint, the kept list and the registry's test,
with a test per input of finding 1. Each test goes red on 1.0.1 or on a fingerprint without that
input: cases 1 to 4, a `package.json`'s `exports` changed, a `node_modules` link retargeted, an
`@types` package added, a base tsconfig edited, and the bug's count.

**Decision** (2026-12-14): the recorded fingerprint, kept and checked in the engine's registry for the
list and the shared read alike. It is the one design measured to follow the disk in every case, at
1.6 to 2.6 ms a call against 147 to 187 ms. Folders and files miss 53 of this repository's files
after a build. A kept read weighs 36 MB and needs the same check. Fixing finding 4, the registry's
test, widens [bug 0705](../bugs/fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md)
to a defect 1.0.1 already has, and the owner is asked before it is built.

## Not measured

- The recorder itself. The fingerprint's completeness rests on the trace (one Linux read of one
  project), and the cost on its 1,852 paths. A workspace, a `paths` alias, `typeRoots` and a
  JavaScript project were not traced.
- macOS and Windows: a `stat`'s cost, a file system's grain of time (the two-second rule assumes none
  is coarser), and a case-insensitive rename.
- Watching the disk (inotify, FSEvents). It was not prototyped: an event arrives after the change, so
  a call just after an edit can come before it, and a full queue drops events. It is not correct by
  construction.
- `is_module_file`'s cache (finding 3) against a file edited from a script to a module.
- The racy rule's cost after a build, when every `dist/` file is new.
