# Bug 1189: `notImportFrom('**/*.css')` finds no `import './a.css'`, and says nothing

## Status

- **State:** Fixed — 2026-12-29, on `a-path-glob-finds-every-relative-import`: an import has the path its name leads to, whether or not a source file is there.
- **Severity:** High. **A false green, in released code**, in every version: a rule that forbids stylesheets, images or a folder of them passes over every import of one, and nothing says so.
- **Origin:** self-found · the measurement of [bug 1181](./1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/css.ts` holds `import './a.css'`. What a rule `modules(p).should().notImportFrom(glob)` found of it in 0.16.0 and in 1.0.0 to 1.2.0, beside an `import './a.js'` that leads to `src/a.ts`:

| the glob                       | `./a.css`, before | `./a.css`, now | `./a.js` |
| ------------------------------ | ----------------- | -------------- | -------- |
| `**/*.css`, `**/a.css`         | **nothing**       | finds it       | nothing  |
| `**/a*`, `**/src/a*`, `src/a*` | **nothing**       | finds it       | finds it |
| `**`                           | **nothing**       | finds it       | finds it |
| `./a.css`                      | finds it          | finds it       | nothing  |

The same for an import with a query (`./a.css?raw`), for one whose file is missing, and for a file of the project's own that has no `import` and no `export`: `import './setup.js'` leads to `src/setup.ts`, and `**/setup.ts` did not find it.
`onlyImportFrom('**/src/**')` reported each of them, which was a false red.

## Root cause

An import had the names of the file it leads to, and its text alone where TypeScript gives it none (`import_names`, `native/crates/eess-ts-native/src/eval.rs`). A text that starts with `./` fits no glob that starts with `**/`, a folder or a star.
TypeScript gives an import no file where it follows none (`.css`, `.vue`, a `.js` without `allowJs`), where the file is not there, where it is a script ("is not a module"), and under `noResolve`.

## Fix

**The path a name leads to is the file it was found to lead to, though TypeScript gives the import none; else the folder of the importing file joined with the name**, and no file need be there. It is settled once, where a load has resolved every import (`ModuleEdge::leads`, `native/crates/eess-ts-native/src/project.rs`), and every rule that asks what a module imports reads it there:
`notImportFrom`, `onlyImportFrom`, `importFrom`, `dependOn`, `onlyHaveTypeImportsFrom`, and the check of a glob that misreads a folder's name.

- The text stays a name of such an import, so `./a.css` finds what it found.
- A name ends at its `?`, and at a `#` in its last part, as a bundler reads it. A `#` before that is in a folder's name (`./C#/a.css`).
- What `onlyImportFrom()` says of such an import names its text, as before, and a baseline knows every finding it knew.

**What changes for a rule that is green today:** `notImportFrom('**/*.css')` turns red on every `./a.css`, rightly. In 871 tsconfigs at hand, 140 of 105,437 imports are relative and are given no file: 76 of `.vue`, 47 of `.css`, eight images, three `.mjs`, and six others. Every one is found by its path now.

**Known limits.** A name under `paths` that leads to no file (`@/a.css`) is known by its text, which `**/*.css` finds and `src/**` does not: [bug 1195](../1195-an-import-by-a-paths-alias-that-leads-to-no-source-file-has-no-path.md). `onlyImportFrom('./**')` reports nothing at all: [bug 1193](../1193-only-import-from-with-a-dot-and-two-stars-cannot-fail.md). `**/*?raw` does not find `./a.css?raw`; `./*?raw` does.
A `.js` file that is imported without its extension and is not taken in (`./old` of `old.js`) has the path `src/old`. None of the 140 is one of these.
The rules that go from file to file passed over the import of a script until [bug 1190](./1190-an-import-of-a-file-that-exports-nothing-is-no-dependency.md).

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/an-import-of-no-source-file-has-a-path.test.ts`: eleven imports, asked by fifteen globs in `notImportFrom`, `importFrom`, `onlyImportFrom` and `dependOn`, under `bundler`, `node16`, `node10` and `classic`; `import()`, a re-export and a type of one; a project held in memory; and what a finding says. 43 of its 63 cases were red.
- [x] A line of `packages/ts/tests/an-import-with-a-query.test.ts` ([bug 1168](./1168-a-stylesheet-imported-with-a-query-is-judged-as-a-source-file.md)) held this fault as a fact, that `**/src/a.css` finds no `./a.css?raw`. It says the contrary now.
- [x] Eighteen rules over 871 tsconfigs at hand, before and after: every finding that came or went is of an import that TypeScript gives no file.
- [x] A baseline written before is green after.
- [x] 24 recorded answers of 0.16.0 are answered otherwise and pinned under this record. 18 of the loader's cases have 67 findings more and none fewer, and five of a project built by hand 21 more and none fewer, each an import that TypeScript gives no source file. A watched session goes on reporting an
      import after its folder is moved away.

Deferred: none
