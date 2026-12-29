# Bug 1166: the npm packages hold no changelog

## Status

- **State:** Fixed — 2026-12-29, on the branch `ci-nonvacuity-shards-even`: every package npm publishes from `packages/` lists `CHANGELOG.md` in its `files`, and a test asks each for it.
- **Severity:** Low. Nothing is judged wrongly. What a release asks of its adopter is written in the changelog, and an adopter who upgrades, or an agent that reads `node_modules`, finds none there.
- **Origin:** adopter · a trial upgrade, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`npm pack --dry-run` in each of the seven packages (`eess`, `eess-ts`, `eess-md`, `eess-mermaid`, `eess-gherkin`,
`eess-crossvalidate`, `eess-binding`) at 1.1.0 (the binding 1.2.0) lists `README.md`, `LICENSE` and `package.json` beside the built files, and
no `CHANGELOG.md`.

## Root cause

npm adds a package's README, licence and `package.json` by itself, and a changelog only where `files` names it. No
`files` did. For `eess-ts` that was a decision, written in `packages/ts/tests/docs/shipped-links.test.ts`: "it carries no
links at all, so it is not in `files`". It carries 27 links by now, and whether a file holds links was never a reason to
leave it out.

## Fix

`CHANGELOG.md` in the `files` of all seven. What each tarball gains, by `npm pack --dry-run --json`:

| package              | packed before | packed after | gained |
| -------------------- | ------------- | ------------ | ------ |
| `eess`               | 244 kB        | 285 kB       | 41 kB  |
| `eess-ts`            | 597 kB        | 684 kB       | 88 kB  |
| `eess-md`            | 148 kB        | 209 kB       | 62 kB  |
| `eess-mermaid`       | 46 kB         | 74 kB        | 28 kB  |
| `eess-gherkin`       | 11 kB         | 34 kB        | 23 kB  |
| `eess-crossvalidate` | 26 kB         | 61 kB        | 35 kB  |
| `eess-binding`       | 40 kB         | 61 kB        | 21 kB  |

Six of the changelogs linked [bug 0190](./0190-the-preset-constructs-nothing-finding-cannot-fire.md) where it lay before
it was fixed, a page that is gone. The link is mended in all six.

Not changed:

- The platform packages (`eess-binding-linux-x64-gnu` and its like), which a release makes from the binding. Nobody
  names one in a `package.json`; each has the binding's version, and the binding beside it holds the changelog.
- The Python distributions, which carry no changelog and no link to one.

## Verification

- [x] Red first: `packages/ts/tests/docs/shipped-links.test.ts` · `it('hold the changelog, in every package npm publishes')`
      names all seven packages without the change and none with it. The packages are read from `packages/`, not listed, so
      one added later is asked too.
- [x] The same file reads the links of every changelog that ships, as it read eess-ts's README: no relative link, and each
      link into this repository names a file that is there. Red first on the six dead links above.
- [x] `npm pack --dry-run` lists `CHANGELOG.md` in all seven.

Deferred: none
