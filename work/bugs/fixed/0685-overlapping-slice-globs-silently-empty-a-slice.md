# Bug 0685: overlapping slice globs silently empty a slice, so a layer violation passes

## Status

- **State:** Fixed — 2026-12-09, in the native release: a slice rule whose `assignedFrom()` globs give a
  file to two slices fails with a configuration finding naming each overlapping pair, their globs, how many files
  and one of them, in either key order, beside the rule's other findings; the first-match assignment is unchanged
  (eess-ts-native's `eval_rest.rs` `overlap_finding`; `docs/slices.md`; the native-engine work's finding 6118).
  Reproduced 2026-12-02 on `main` at 001b6230 through the public eess-ts entry.
- **Severity:** High — a false green: with one key order a layer rule reports the violation, and with the
  same globs in the other order it passes, with no finding that a declared slice holds no file.
- **Origin:** self-found · the architect lens of [proposal 029](../../proposals/029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review (PR #353) noted the silent overlap;
  PR #354's method review measured the false green; reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

`slices(p).assignedFrom({ all: 'src/**', inner: 'src/a/b/**' })` gives every file to `all`, the first
key whose glob matches, so `inner` is empty. A rule over those slices then cannot see a dependency on
`inner`: `respectLayerOrder('inner', 'all')` passes over `src/a/x.ts` importing `src/a/b/y.ts`. Declared
as `{ inner: 'src/a/b/**', all: 'src/**' }`, the same rule reports `Layer "all" imports higher layer
"inner"`. Nothing reports that `inner` matched files the `all` glob had already taken.

The behaviour is stated only in the internal function's comment, "A file matching multiple globs is
assigned to the FIRST matching slice" (`packages/ts/src/models/slice.ts` line 215 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/eval_rest.rs`)); the public guide for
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
(`packages/ts/src/models/slice.ts` lines 258-263 at 8595143), and nothing compares a slice's own glob with the files it
received, so a slice whose files were all taken by an earlier, broader glob is empty without a finding.

## Fix

Not designed. Reporting a file that matches more than one slice's glob, or a declared slice left empty
by overlap, would make the order irrelevant to the verdict; which of the two is a design choice.

## Verification

- [x] Red first, through `slices().assignedFrom()` from the public entry: the overlapping definition is
      reported, in both key orders. _Done:_ the Reproduction on the native release's tree reports the overlap in both key orders (and the
      layer violation beside it in the first); eess-ts-native's
      `eval_rest::tests::overlapping_slice_globs_are_reported_in_either_key_order`.
- [x] A non-overlapping definition reads as today. _Done:_ `eval_rest::tests::disjoint_slice_globs_report_no_overlap`, and the generated rule files'
      disjoint definitions (`s/assigned-relative`, `s/assigned-empty`) answer as before.
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none
