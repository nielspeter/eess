# Bug 1278: doctor tells of a dead glob to write the one that stands beside it

## Status

- **State:** Fixed. Reproduced through the public door on the packages of eess-ts 1.5.0.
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

The text was made of the glob alone (`dead()` in `native/crates/eess-ts-native/src/eval/targets.rs`, new with the report of dead targets in [plan 1248](../../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md)). What else the rule forbids was not asked.

## Fix

Each glob is asked with the others that the rule forbids by. Only those of a step that is as strict count: `onlyHaveTypeImportsFrom()` lets through what `notImportFrom()` does not.

- **The same module in another ending**, and that one is there: no finding. So it was with braces since [bug 1241](./1241-a-brace-with-one-half-that-names-nothing-is-green.md): a module that is written in each of its endings means whichever there is, and `db.ts` is what an import of `db.js` leads to. The ground of such a glob is `not-asked`, with the reason. The endings are those of TypeScript and JavaScript, or none (`**/src/db/db`). A folder of that name is another thing: `'src/db'` beside `'src/db.ts'` is told where a folder `src/db` is there, as `check` tells it.
- **Any other glob that nothing meets** is told as before. Where the rule has the glob that would be offered, the text says so, and that this one can go. It still says how to declare the glob missing: beside `src/v2/**`, a ban on `src/v1/**` may be there on purpose.
- **A folder beside what is in it** (`'src/infra', 'src/infra/**'`) says the same. `check` is not red for the folder there, so `doctor` no longer takes it for the reason why such a rule examined nothing.

This record first asked for the second text in the first case too, "remove this one". Nothing is wrong with a rule that names a module in both of its endings, and the braces had been settled so already.

What `check` finds is not touched.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/doctor-names-a-dead-target.test.ts`, "beside another of the same rule". The case that was green from the start holds what must stay told: such a glob by itself, beside one that nothing meets either, and beside one of a step that finds less.
- [x] The engine's own test holds the text for the half of a brace.
- [x] Another holds that a rule that examines nothing is still told so where it has a folder beside what is in it.
- [x] Over the real rule that it was found on, by `diagnose()`: 1.5.0's engine told two of its three spellings of one module, and this one tells none. A dead glob of another rule of that project is told by both, and what `check` finds is the same.
