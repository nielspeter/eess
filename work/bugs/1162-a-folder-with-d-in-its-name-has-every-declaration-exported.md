# Bug 1162: in a folder with `.d.` in its name, every declaration of a module is told as exported

## Status

- **State:** Draft. Reproduced through the public door on this tree; 0.16.0 answers right. No red test is written.
- **Severity:** Medium: a rule's own function is told something untrue, which most likely makes a false red (a rule over what a module exports, over what it does not). No project is known to have such a folder.
- **Origin:** self-found · the fix of [bug 1160](./fixed/1160-functions-holds-no-exported-function-or-method-of-a-d-cts-or-d-mts-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`v1.d.old/src/a.ts`, a plain module:

```ts
const kept = 1
export const used = kept
function inner() {
  return 1
}
inner()
```

`f.getExportedDeclarations()` in a function of one's own answers `used` on 0.16.0. On this tree it answers `inner`, `kept` and `used`. The same file in a
folder named `plain/` is answered right. Not asked: which of eess's own rules read the same table.

## Root cause

`is_declaration_file` in `native/crates/eess-ts-native/src/exported.rs` looks for `.d.` in the whole path, where TypeScript looks in the file's name. A `.ts` file
under such a folder is taken for a declaration file, in which a top-level declaration is exported unless something says otherwise. The crate has the
right question already, `project::is_declaration_file`, which every other place asks.

## Fix

Not built: that function, and this copy taken out.

## Verification

- [ ] Red test written first, through the public door: the file above in both folders.
- [ ] eess's own rules over exports asked in such a folder, and the severity settled by what they do.

Deferred: none
