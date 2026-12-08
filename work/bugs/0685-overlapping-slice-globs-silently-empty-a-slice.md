# Bug 0685: overlapping slice globs silently empty a slice, so a layer violation passes

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230 through the public eess-ts entry; no red
  test yet. Record only.
- **Severity:** High — a false green: with one key order a layer rule reports the violation, and with the
  same globs in the other order it passes, with no finding that a declared slice holds no file.
- **Origin:** self-found · the architect lens of [proposal 029](../proposals/029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review (PR #353) noted the silent overlap;
  PR #354's method review measured the false green; reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

`slices(p).assignedFrom({ all: 'src/**', inner: 'src/a/b/**' })` gives every file to `all`, the first
key whose glob matches, so `inner` is empty. A rule over those slices then cannot see a dependency on
`inner`: `respectLayerOrder('inner', 'all')` passes over `src/a/x.ts` importing `src/a/b/y.ts`. Declared
as `{ inner: 'src/a/b/**', all: 'src/**' }`, the same rule reports `Layer "all" imports higher layer
"inner"`. Nothing reports that `inner` matched files the `all` glob had already taken.

The behaviour is stated only in the internal function's comment, "A file matching multiple globs is
assigned to the FIRST matching slice" (`packages/ts/src/models/slice.ts:215`); the public guide for
`assignedFrom` (`docs/slices.md:38-55`) does not mention it.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, in a scratch folder holding
`tsconfig.json` (`{ "compilerOptions": { "module": "Node16", "moduleResolution": "Node16", "strict": true }, "include": ["src"] }`),
`src/a/x.ts` (`import { y } from './b/y.js'` and `export const x = y`) and `src/a/b/y.ts`
(`export const y = 1`), save as `repro.mjs` and run `node repro.mjs <path-to-eess>`:

```js
const { project, slices } = await import(`${process.argv[2]}/packages/ts/dist/index.js`)
const p = project('tsconfig.json')
for (const def of [
  { inner: 'src/a/b/**', all: 'src/**' },
  { all: 'src/**', inner: 'src/a/b/**' },
]) {
  const v = slices(p)
    .assignedFrom(def)
    .should()
    .respectLayerOrder('inner', 'all')
    .rule({ id: 's' })
    .violations()
  console.log(Object.keys(def).join(','), v.length, 'violations, examined', v.examined)
}
```

It prints `inner,all 1 violations, examined 2` and then `all,inner 0 violations, examined 1`.

## Root cause

Slice assignment walks the keys in declaration order and stops at the first glob that matches
(`packages/ts/src/models/slice.ts:258-263`), and nothing compares a slice's own glob with the files it
received, so a slice whose files were all taken by an earlier, broader glob is empty without a finding.

## Fix

Not designed. Reporting a file that matches more than one slice's glob, or a declared slice left empty
by overlap, would make the order irrelevant to the verdict; which of the two is a design choice.

## Verification

- [ ] Red first, through `slices().assignedFrom()` from the public entry: the overlapping definition is
      reported, in both key orders.
- [ ] A non-overlapping definition reads as today.
- [ ] `npm run validate` green.

Deferred: none
