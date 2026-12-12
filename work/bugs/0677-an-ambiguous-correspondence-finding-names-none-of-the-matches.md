# Bug 0677: an ambiguous correspondence finding names none of the matches

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230 through the public eess-md entry; no
  red test yet. Record only.
- **Severity:** Low — fails closed: the ambiguity is reported, at the left element's own place. But
  the finding says only that the element "matches multiple" right elements, never which, so the author
  has to rebuild the join by hand to find what to fix.
- **Origin:** self-found ·
  [proposal 029](../proposals/029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review
  (the architect lens found that `correspondence()` already expresses "claimed by exactly one", and
  that this message is its one gap); reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

A left element whose key matches several right elements is reported as
`<left label> "<name>" matches multiple <right label>s — the correspondence is ambiguous`
(`packages/core/src/correspondence.ts` line 244 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/host_rule.rs`)). The right elements it matched are not named. Used to say
"every document is claimed by exactly one selection", the finding reads
`document "guides/how-to/y.md" matches multiple claims`, and does not say that the claimers are
`guides` and `howTo`.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs` (under a second):

```js
import { corpusFromText, docs, resideInFolder, correspondence } from './packages/md/dist/index.js'
const c = corpusFromText({
  'guides/x.md': '# X\n',
  'guides/how-to/y.md': '# Y\n',
  'other/z.md': '# Z\n',
})
const selections = {
  guides: resideInFolder('guides/**'),
  howTo: resideInFolder('guides/how-to/**'),
}
const all = docs(c).select({ label: 'document', identify: (d) => ({ name: d.relPath }) })
const claims = Object.entries(selections).flatMap(([name, p]) =>
  docs(c)
    .that()
    .satisfy(p)
    .select({ label: name, identify: (d) => ({ name: d.relPath }) })
    .elements.map((d) => ({ by: name, doc: d })),
)
const right = {
  label: 'claim',
  elements: claims,
  identify: (k) => ({ name: `${k.by}:${k.doc.relPath}` }),
}
const v = correspondence({
  left: all,
  right,
  keyBy: { left: (d) => d.relPath, right: (k) => k.doc.relPath },
})
  .should()
  .beComplete({ direction: 'left-to-right' })
  .rule({ id: 'claims/once' })
  .violations()
for (const x of v) console.log(x.message)
```

It prints:

```text
document "other/z.md" has no matching claim
document "guides/how-to/y.md" matches multiple claims — the correspondence is ambiguous
```

## Root cause

`matchSelections` returns `leftAmbiguous` as the left elements alone
(`packages/core/src/matching.ts:24`, filled at lines 70 and 91 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/matching.rs`)), so the right elements each one
matched are gone before the message is written (`packages/core/src/correspondence.ts` lines 238-246 at 8595143).
The pairs are known at that point: the matching counts them.

## Fix

Not designed. The obvious shape is to carry each ambiguous left element's matches and name them,
through the right side's `identify`, in the finding, bounded the way other findings bound a long list.

## Verification

- [ ] Red first, through `correspondence()` from the public entry: the ambiguous finding names every
      right element the left element matched.
- [ ] A left element with exactly one match and one with none read as today.
- [ ] `npm run validate` green.

Deferred: none
