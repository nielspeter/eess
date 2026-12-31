# Bug 1279: a ban on the project's folder `events` is red for `import 'node:events'`

## Status

- **State:** Fixed — 2026-12-31, on `a-folder-named-as-a-node-module`: the name that a file does not write is asked only of a glob that names the module.
- **Severity:** High. A right rule is red, and `onlyImportFrom()` of the folder passes the import in silence. It was in the engine of the tag v1.4.0, and never published.
- **Origin:** self-found by broad rules over a made-up project, while the release was tried. Since [bug 1240](./1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md).
- **Reported:** 2026-12-31 · **Fixed:** 2026-12-31

## Symptom

[Bug 1240](./1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) had an import of a module of Node's own matched by both its names. The name that the file did not write met globs that are paths. In a project with a folder `src/events/`:

| rule, over `import 'node:events'`  | eess-ts 1.4.0 | the tag   | is right |
| ---------------------------------- | ------------- | --------- | -------- |
| `notImportFrom('**/events/**')`    | green         | **red**   | green    |
| `onlyImportFrom('**/events/**')`   | red           | **green** | red      |
| `notImportFrom('!**/events/**')`   | red           | **green** | red      |
| `notImportFrom('events', 'fs/**')` | green         | red       | red      |

The same for each module whose name a folder may have: `crypto`, `http`, `path`, `url`, `util`, `stream`, `process`, `os`, `fs`.

## Reproduction

`src/events/bus.ts`, `src/app/a.ts` with `import 'node:events'`, and:

```ts
modules(p).that().resideInFolder('src/app').should().notImportFrom('**/events/**')
```

## Root cause

`Context::target` (`native/crates/eess-ts-native/src/eval.rs`) gave each glob every name of the import: the paths of the file that it leads to, its text, and the other name of a module of Node's own. picomatch's `**/` may match nothing, so `**/events/**` matches the text `events`. That is so in 1.4.0 too, for a file that writes `from 'events'`. The other name took it to every file that writes `from 'node:events'`, as most do.

## Fix

What a file writes is matched by every glob, as in 1.4.0. The other name, which no file wrote, is asked only of a glob that names the module (`Modules`, `native/crates/eess-ts-native/src/node_names.rs`), at the one place where an import meets a glob. So each rule that asks there has it.

What names a module:

- **The first name of the glob says something of a name.** It has a letter or a digit, and does not begin with `*`, `.` or `/`: `fs`, `node:fs`, `fs/**`, `fs/promises`, `node:*`, `f?`, `@(fs|path)`. A leading `!` is taken off first, and negates over the names that the glob is asked of.
- **`!(events)` and `[^e]*` do not.** They say what the name is not, and `node:events` is not `events`: the tag had `onlyImportFrom('!(events)')` pass `from 'events'`.
- **With a slash after the first name** (`events/**`), only where no path of the project begins with that name: no folder of it at the root of the project (of any, in a workspace) or in the tsconfig's `baseUrl`, read or on the disk, and no key of its `paths`. One name with no slash is an import's text, and always the module.
- **Braces in the first name: each half by itself.** `{fs,**/events/**}` is Node's `fs` and the project's folder. A half is asked as it reads in its braces: `{node:*,fs}/**` finds `node:events`, and `node:*/**` does not, for picomatch reads a closing `/**` otherwise after a star.

A glob led by a star never counts, also where it has letters (`*:events`), so the answer to each such glob is that of 1.4.0.

### Each rule by each form

`import 'node:events'` and `import 'node:fs'`, in a project with `src/events/`. **=**: the tag and now are as 1.4.0; **back**: the tag was not, and now is; **1240**: differs from 1.4.0 as [bug 1240](./1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) has it, and the changelog says so.

| rule                                                                         | `**/events/**` `**/events` `./events/**` `!**/events/**` | `*/events/**` | `events` `node:events` `!node:events` `fs/**` `fs/promises` `node:*` | `events/**` `!events/**` | the same, `events/` at the root | `{**/events,fs}` `{fs,src/events}/**` |
| ---------------------------------------------------------------------------- | -------------------------------------------------------- | ------------- | -------------------------------------------------------------------- | ------------------------ | ------------------------------- | ------------------------------------- |
| `notImportFrom()`, `onlyImportFrom()`, and each `…WithOptions()`             | back                                                     | =             | 1240                                                                 | 1240                     | back                            | 1240, for `fs`                        |
| `onlyHaveTypeImportsFrom()`                                                  | back                                                     | =             | 1240                                                                 | 1240                     | back                            | 1240, for `fs`                        |
| `importFrom()` and `notImportFrom()` as filters                              | back                                                     | =             | 1240                                                                 | 1240                     | back                            | 1240, for `fs`                        |
| `dependOn()`                                                                 | back                                                     | =             | 1240                                                                 | 1240                     | back                            | 1240, for `fs`                        |
| `restrictedPackages`, and `shared` with `strict`, of `layeredArchitecture()` | back                                                     | =             | 1240                                                                 | 1240                     | back                            | 1240, for `fs`                        |
| `shared` of `strictBoundaries()`                                             | back                                                     | =             | 1240                                                                 | 1240                     | back                            | 1240, for `fs`                        |

`{fs,events}/**` is **1240** for both names, and with `events/` at the root for `fs` alone.

- **`expectMissing()`** is in no published version. `notImportFrom('**/events/**').expectMissing('**/events/**')` had expired by an import of `node:events`, and it does not now. `'events/**'` has, where no folder is there.
- **`doctor`** and `diagnose()` answer as before the fix. They call no ban on `**/events/**` dead, for `from 'events'` may be written any day, and the glob finds it.

### What stays

- `'**/events/**'` finds `from 'events'`, as in 1.4.0.
- Where `package.json` asks for npm's `buffer`, a ban on `'buffer'` finds the package and `node:buffer`. [Bug 1240](./1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) decided it. The changelog had said that the two are apart there; it is corrected.
- `notImportFrom('fs')`, where it said "write `node:fs`", is red for the files that do. No glob says it now. `docs/modules.md` has a condition that does.

## Verification

- [x] Red test first, through `rule.violations()`: `packages/ts/tests/a-folder-named-as-a-module-of-node.test.ts`. 45 of its first 90 were red, and the other 45 say what [bug 1240](./1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) is to keep.
- [x] Against the published 1.4.0, over 4,500 random globs with Node's names in them (4,257 different ones) and two projects: 6,248 answers for globs led by a star or a dot, each that of 1.4.0. The tag differed in 492 of them.
- [x] The table above: 13 rules by 17 globs over two projects, asked of 1.4.0, of the tag and of the fix.
- [x] 21 guards broken in turn, each in a build of its own: 19 red, with the tests named and none timed out. Of the other two, one is a check for a leading `.` that no glob needs, for no module's name begins with one. The other is of braces within braces, and a test holds it now.

Deferred: none
