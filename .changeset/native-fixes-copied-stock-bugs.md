---
'@nielspeter/eess-ts': major
'@nielspeter/eess': major
---

**Breaking (@nielspeter/eess-ts):** six answers eess-ts gave wrongly are fixed. Each can change a
finding a rule reports:

- **A class or function body finding is anchored at the offending code** (bug 0304). The finding of
  `notContain`, `useInsteadOf` and the `no…` body conditions on `classes()` and `functions()` now
  carries the line its message names (`… at line 9`), as the `modules()` variant always did; it
  carried the class's or the function's own line. An inline `// eess-exclude <rule-id>: <reason>`
  covers the line after it, so a single-line waiver written above the class or function no longer
  covers such a finding: move it above the offending line, or fence the body with
  `eess-exclude-start` / `eess-exclude-end`. A baseline is not affected (it keys body findings by
  their identity, not their line).
- **`export * as ns from`, and `export { ns }` of `import * as ns`, are judged by uses of `ns`**
  (bug 0671). `noUnusedExports()` reported such an export used or unused by the first statement of
  the module it names; it is now used where another file imports, re-exports or reads `ns`. Expect
  findings on exports of whole modules nothing imports, and none on ones that are.
- **An ES module's imports resolve as TypeScript resolves them** under `node16` and `nodenext`: an
  `.mts` file, or a `.ts` file whose `package.json` says `"type": "module"`, resolves its imports in
  ES module mode (no extension added, no folder `index`, a package's `exports` read under `import`),
  and a `.cts` file or one of a CommonJS package in CommonJS mode, also under `bundler` in
  `node_modules`. A module edge, the files of a project and every rule over imports follow.
- **A CommonJS module's exports are judged whatever comes first**: the first module a rule asked
  had none when the type checker did not exist yet, so findings came and went with rule order.
- **A `.json` module of several values is searched**, value by value: an `expression()` or
  `comment()` search of one failed the rule file with `Debug Failure. False expression.`.
- **A structural condition handed to `functions()`, `calls()` or `jsxElements()` is refused by name**
  (`notExist`, `beExported`, `conditionHaveNameMatching`, `conditionResideInFile`,
  `conditionResideInFolder` from the package root): an `ArchConfigError` that names the condition and
  the function's own one to use (`functionNotExist()`, …), whatever the rule selects. It threw
  `node?.getKind is not a function` over a matching element and passed over none.

`@nielspeter/eess`: its host reads the engine's refusal as the `ArchConfigError` it names.
