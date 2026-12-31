# Bug 1278: doctor tells of a dead glob to write the one that stands beside it

## Status

- **State:** Draft. Reproduced through the public door on the packages of eess-ts 1.5.0.
- **Severity:** Low. The glob is dead, as `doctor` says, and the rule works by the other one. The advice sends its reader to write what the rule has.
- **Origin:** self-found, running `diagnose()` over a real project's rules with eess-ts 1.5.0, where one rule writes a module in its three spellings
- **Reported:** 2026-12-30

## Symptom

`src/db/db.ts` is there, and is imported as `./db/db.js`:

```ts
modules(p)
  .that()
  .resideInFolder('src/**')
  .should()
  .notImportFrom('**/src/db/db.js', '**/src/db/db.ts')
```

`check` finds the import. `eess-ts doctor` exits 1:

```
nothing meets "**/src/db/db.js", so the rule forbids nothing by it: … "**/src/db/db.ts" is there (src/db/db.ts): if it
is meant, write "**/src/db/db.ts". If it is right that nothing is there, not yet or no longer, declare it:
.expectMissing('**/src/db/db.js', { not: '**/src/db/db.ts' }).
```

| the call                               | what `doctor` says of it                         |
| -------------------------------------- | ------------------------------------------------ |
| `'**/src/db/db.js', '**/src/db/db.ts'` | the text above: write the second, which is there |
| `'**/src/db/db.js'`                    | the same text, and there it is right             |
| `'**/src/db/db.{js,ts}'`               | nothing                                          |

A glob is read against the file that an import leads to, and that is `db.ts`, whatever ending the import writes.

## Root cause

The text is made of the glob alone (`dead()` in `eval/targets.rs` of the engine's crate, new with `doctor`'s report of dead targets). What else the same step forbids is not asked.

## Fix

Not built. Where the glob that would be offered is one of the step's own, the text says that this one can go: "`**/src/db/db.ts` is in the rule already, and is what an import of `db.js` leads to: remove this one."

## Verification

- [ ] Red test written first, through the public door: the first row says that the glob can go, and offers neither to write the other nor to declare. The second row reads as it does.
