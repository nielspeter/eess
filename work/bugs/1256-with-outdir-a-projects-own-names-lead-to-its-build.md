# Bug 1256: with `outDir`, a project's own names lead to its build and not to its source

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0), TypeScript 5.9, Node 24. No red test is written.
- **Severity:** Medium. **A false green, in released code**: a ban by path misses an import that is written by the project's own name, or by a `#` name.
- **How often:** in no import at hand. Of 108 configurations, 37 have an `outDir`; the `exports` of 12 lead into it, and the `imports` of none. Files of 2 configurations write such a name, 7 in all, and none of them is led to a source file.
- **Origin:** the review of [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md)'s fix, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

```jsonc
// package.json
{
  "name": "app",
  "imports": { "#lib/*": "./dist/lib/*.js" },
  "exports": { "./lib/*": "./dist/lib/*.js" },
}
// tsconfig.json
{ "compilerOptions": { "rootDir": "src", "outDir": "dist" } }
```

`import '#lib/k'` and `import 'app/lib/k'` lead TypeScript to `src/lib/k.ts`, whether `dist` is there or not. eess says `dist/lib/k.d.ts`, or nothing where `dist` is not built. So `notImportFrom('src/lib/**')` reports neither. It is so from an ES module, from a CommonJS file and under `bundler`.

## Root cause

By reading. TypeScript's `tryLoadInputFileForPath` turns a target in `outDir` or `declarationDir` to the file of the source folder that is built to it, before it looks for the target itself. It knows the source folder by `rootDir`, by the folder of the configuration under `composite`, or else by the file that asks. Neither the resolver nor `project/exports.rs` does so.

## Fix

Not designed. `project/exports.rs` knows the target, and is asked where the resolver finds nothing. Where `dist` is built the resolver finds a declaration there, and the engine asks no further.

## Verification

- [ ] Red test written first, through the public door: `#names` and the project's own name, with and without `dist`, with `rootDir`, with `composite` and with neither, beside TypeScript's own answer.
