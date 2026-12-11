# Bug 0447: `adrEnforcement` reads a dotted name such as `it.skip` as a file path and reports it missing

## Status

- **State:** Fixed — 2026-12-09, in the native release (finding 6089): a backticked name in a Mechanism
  cell is a cited file when it has a `/`, starts with a dot, or ends in a file's extension;
  `it.skip`, `describe.each`, `process.env` and a version such as `1.2` are not. Recorded 2026-10-16.
- **Severity:** Low — a false red, not a false green; but the workaround is turning
  `verifyCitations` off, which turns off the real check too.
- **Origin:** inbound · an adopter monorepo (unnamed), feedback on [proposal 017](../../proposals/017-md-blocks-to-check-a-documents-shape.md), verified here.
- **Reported:** 2026-10-16

## Symptom

At the native cutover the citation reader is in eess-md-native (`crates/eess-md-native/src/adr.rs`,
`cited: self.path.all_group1(mechanism)` about line 290, and lines 418-426), which keeps stock
8595143's `PATH_RE`; packages/md/src/rules/adr.ts no longer holds `PATH_RE`.

`adrEnforcement` treats any backticked span shaped `name.ext` in a Mechanism cell as a cited file
(`PATH_RE`, `packages/md/src/rules/adr.ts:38`). Reproduced on an ADR whose Enforcement rows mention
`` `it.skip` ``, `` `describe.each` `` and `` `process.env` ``: each is reported as
`adr/citations-resolve` "cites missing file". A real `` `vitest.config.ts` `` in the same row
resolves. Adopters then pass `verifyCitations: false`, which also stops checking the paths that are
real.

Related, not this bug: [bug 0128](../0128-enforcement-status-is-the-cell-nothing-derives.md) (the Status column is validated by nothing).

## Fix

Decide what a citation is so that a dotted identifier is not one: for example, a path needs a
separator or a known extension, or the cell's identifiers are resolved and the rest reported as
unread. [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s rule applies: a string that names code is resolved, or the rule says why not.

## Verification

- [x] Red first: the three-row ADR above — eess-md-native's `adrEnforcement` test (finding 6089),
      red on 8595143's reading.
- [x] Green: the dotted names are not reported as files, `vitest.config.ts` still resolves, and a
      missing real path still reds

Deferred: none
