# Bug 0671: `haveNoUnusedExports` judges `export * as ns` by the target file's first token

## Status

- **State:** Fixed — 2026-12-09, in the native release: an export of a whole module (`export * as ns from`,
  `export { ns }` of `import * as ns`) is used where another file imports, re-exports or reads `ns`,
  followed through re-exports and `export *` as any name is; the first-token reading is gone
  (eess-ts-native's `unused.rs`; the native-engine work's findings 0005 and 6086). Reproduced 2026-11-28 on
  main at 8595143c, in both directions. The handover's second shape (an interface merged with a const of
  the same name) did **not** reproduce; see the last section.
- **Severity:** High — a false green. An `export * as ns from './m'` that nothing imports passes
  whenever the first token of `m` resolves to a symbol referenced outside the barrel. Measured on
  eess's own source: `classPredicates` (`packages/ts/src/predicates/index.ts` line 13 at 8595143 (the file has changed since)) is referenced by
  no file, and `eess/no-unused-exports` passes it. The same mechanism also gives a false red.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

For a namespace re-export `export * as h from './helpers.js'`, whether `h` is reported as unused
does not depend on whether anything uses `h`. Measured 2026-11-28 at 8595143c, Node 24.22.0,
ts-morph 27.0.2:

| `helpers.ts` begins with   | who uses `h`                                                   | verdict on `h`                  |
| -------------------------- | -------------------------------------------------------------- | ------------------------------- |
| `export const VERSION = 1` | `main.ts` imports `h`, calls `h.VERSION` and `h.helper()`      | **reported unused** (false red) |
| `const VERSION = 1`        | nothing; `main.ts` imports `helper` from `helpers.ts` directly | **passes** (false green)        |

The false red:

```text
Architecture Violation [1 of 1]
  Rule: fx/no-unused-exports — should have no unused exports
  barrel.ts exports "h" which is not referenced by any other file
  src/barrel.ts:1 — barrel.ts
✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (726ms)
```

The false green prints `✓ eess-ts — 1 rule across 1 file · 0 failing (798ms)`.

On eess itself, the rule run over `packages/ts/tsconfig.build.json` and selecting only
`**/src/predicates/index.ts` exits 0. A `notExist()` run of the same selector confirms the file is
selected. `grep -rn classPredicates packages/` finds only its own declaration.

## Reproduction

From the root of an eess checkout, after `npm ci && npm run build`, in a fixture directory inside the
checkout:

`tsconfig.json`:

```json
{
  "compilerOptions": {
    "strict": true,
    "module": "Node16",
    "moduleResolution": "Node16",
    "target": "ES2022",
    "noEmit": true
  },
  "include": ["src"]
}
```

`src/barrel.ts`:

```ts
export * as h from './helpers.js'
```

`unused.rules.ts`:

```ts
import { project, modules } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
export default [modules(p).should().haveNoUnusedExports().rule({ id: 'fx/no-unused-exports' })]
```

False red. `src/helpers.ts`:

```ts
export const VERSION = 1
export function helper(): number {
  return VERSION
}
```

`src/main.ts`:

```ts
import { h } from './barrel.js'
console.log(h.VERSION, h.helper())
```

`node ../packages/ts/dist/cli/bin.js check unused.rules.ts` reports `h` and exits 1. `tsc -p
tsconfig.json` is clean, and every export is used.

False green. Change `src/helpers.ts`'s first line to `const VERSION = 1` (not exported) and
`src/main.ts` to:

```ts
import { helper } from './helpers.js'
console.log(helper())
```

The same command exits 0. Nothing imports `h`.

## Root cause

`findUnusedExportsInFile` (`packages/ts/src/conditions/reverse-dependency.ts` line 292 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/unused.rs`)) takes each name's
first declaration from `getExportedDeclarations()` (lines 294 and 298) and asks
`hasExternalReference(firstDecl, sf)` (line 300). For `export * as h from './helpers.js'`, that
declaration is the **`SourceFile` of `helpers.ts`**, not a node naming `h`.

`hasExternalReference` calls `languageService.findReferencesAsNodes(declaration)` (line 341).
For a `SourceFile` ts-morph calls `findReferencesAtPosition(sf, sf.getStart())` (lines 18344–18347
of ts-morph 27's `dist/ts-morph.js`, measured by the enforcement review), so the search runs at the
file's first token. The
question becomes "is whatever the first token of `helpers.ts` resolves to referenced?", which has
nothing to do with `h`:

- `export const VERSION = 1`: the first token is the `export` keyword of a variable statement. No
  symbol, no references, so `h` is "unused" whatever its use.
- `const VERSION = 1`: the search finds `VERSION`'s use inside `helpers.ts`. A reference counts as
  external when it is outside the **barrel** (`selfPath` is the barrel's path, line 337, compared at
  line 343), so a use inside the target file itself makes `h` "used".
- `packages/ts/src/predicates/class.ts` begins `import type { ClassDeclaration } from 'ts-morph'`.
  The search for `classPredicates` returns 131 references to ts-morph's `ClassDeclaration`, spread
  over 17 to 19 files depending on how each review counted (the method review: 23 in `class.ts`; the
  enforcement review: 9), most of them outside `class.ts`, so `classPredicates` passes. The gate's
  run confirms it: `eess-ts check arch.internal.rules.ts` exits 0 with no word on `classPredicates`,
  no waiver and no exclusion matching the file, and one `;` line added at the top of `class.ts` makes
  the same run red on `packages/ts/src/predicates/index.ts` line 13 at 8595143 (the enforcement review). This was
  measured with `packages/ts`'s tsconfig; the dogfood rule runs the six-package workspace.

**A second shape, the same mechanism.** `import * as ns from './m'; export { ns }` with nothing
importing `ns` is also a false green (the enforcement review). A fix that searches the `export * as`
name does not reach it.

[Proposal 010](../../proposals/010-ts-performance-at-scale.md) measured this same
`export * as classPredicates` (lines 35 and 267) and concluded the reference search reports it used,
for another reason; this record shows that answer depends on `class.ts`'s first token. Its bound-names
mechanism (ask C) would hide the false red only when another file binds `ns` by name, and not touch
the false green. [Bug 0299](../0299-a-failed-reference-lookup-counts-as-a-use.md) is the same rule's
"a failed lookup counts as a use".

[Bug 0168](./0168-no-unused-exports-misses-barrel-re-exports-and-inline-type-imports.md) is the
same rule's blind spot for `export { … } from` and inline `type` specifiers. It is a different
mechanism: there the use is not counted; here the wrong thing is searched.
[Bug 0265](./0265-a-barrel-reports-a-re-export-at-another-files-line.md) fixed only the line
such a finding is reported at.

## Fix

Not designed. The obvious candidate: for a namespace export, search references of the
`NamespaceExport` name node (`h` in `export * as h`) instead of the target `SourceFile`. Any other
export kind whose first declaration is a `SourceFile` should be checked for the same thing.

An unused-exports speed change in a separate clone (`ModuleEdge.boundNames`, uncommitted) proves an
export used when another file binds its name, and skips the search. That would hide the false red
above incidentally, because `main.ts` binds `h`. It does not touch the false green, which comes from
the search itself, nor a false red where `h` is reached without being bound by name (for example
`import * as b from './barrel.js'; b.h.helper()`). The search is still wrong after it.

## Verification

- [x] Red first: through `modules(p).should().haveNoUnusedExports()`, the false-green fixture above
      must report `h`. It passes today.
      _Done:_ `unused.rs`' `an_export_of_a_whole_module_is_used_where_its_name_is_imported_or_read`.
- [x] The false-red fixture must not report `h`. It reports it today. _Done:_ the same test.
- [x] Both verdicts hold whatever `helpers.ts` begins with (exported const, local const, import,
      function).
      _Done-otherwise:_ nothing reads the target's first token any more.
- [x] Red first, the second shape: `import * as ns from './m'; export { ns }` with nothing importing
      `ns` must report `ns`. It passes today. _Done:_ the same test.
- [x] `classPredicates` in `packages/ts/src/predicates/index.ts` is then reported by
      `check:arch`, and is deleted or waived with a reason in the same change. _Done:_ reported,
      and the re-export deleted in the same release; `check:arch` exits 0.
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none

## The merged interface and const did not reproduce

The handover also named an interface merged with a same-named const as falsely reported. Eight shapes
were run at 8595143c, and eess-ts reported none of them: interface first then const, used as a value
only, as a type only, and as both; const first then interface, used each way; a JSDoc block on each
declaration; a `type` alias with a const; and the merged name consumed through
`export { Shape } from` in a barrel. In
eess's own source the only merged pairs are in the generated
`packages/mermaid/src/parser/generated/ast.ts`. That file is outside the dogfood rule (it is
`GENERATED` in `arch.internal.rules.ts`), and the merged names eess-ts reports there
(`ClassMember`, `Directive`, `Note` and others) appear outside `ast.ts` only inside the grammar's
JSON string in `grammar.ts`, so they are not false findings. The shape that reproduces needs to be
handed over before it can be recorded: returned to the native-engine session, which handed it over,
on 2026-11-29.
