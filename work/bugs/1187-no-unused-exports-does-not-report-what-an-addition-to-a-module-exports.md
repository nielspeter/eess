# Bug 1187: `noUnusedExports()` does not report a name that a `declare module './b.js'` adds to a module

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0; 0.16.0 reports it. No red test is written.
- **Severity:** Medium. A false green, for a name that another file adds to a module and a barrel hands on. Such an addition is written to be used elsewhere and is rare in a project's own sources.
- **Origin:** self-found · the fix of [bug 1183](./fixed/1183-an-addition-to-a-module-counts-one-name-where-one-of-them-says-export.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/b.ts` exports `own`, `src/barrel.ts` is `export * from './b.js'`, and `src/adds.ts` holds:

```ts
import './b.js'
declare module './b.js' {
  export interface Added {
    a: 1
  }
  export const also: 1
}
```

Nothing imports any of the three. What `noUnusedExports()` reports of `barrel.ts`:

| version | unused                 |
| ------- | ---------------------- |
| 0.16.0  | `own`, `Added`, `also` |
| 1.2.0   | **`own`**              |

`haveMaxExports()` counts all three in both. In a module without a barrel, `b.ts` itself, both report `own` alone.

## Root cause

By reading: `native/crates/eess-ts-native/src/unused.rs` does not ask for what other modules add (`Facts::augments`); `rest.rs`, which counts and names the exports, does.

## Fix

Not built.

## Verification

- [ ] Red test written first, through the public door: the three files above, and one that uses an added name.

Deferred: none
