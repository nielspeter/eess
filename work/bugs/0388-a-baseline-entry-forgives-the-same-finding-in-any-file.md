# Bug 0388: a baseline entry forgives the same finding in any file

## Status

- **State:** Draft — measured; no red test yet. Fix direction decided (option E, 2026-10-06); built by
  [plan 0532](../plans/0532-a-baseline-entry-matches-only-the-file-it-was-written-for.md), split from [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md), after [spike 0395](../spikes/0395-what-an-accepted-entry-without-a-file-does-under-per-file-grouping.md).
- **Severity:** High — **a baseline forgives a finding nobody reviewed.** Fix the file you
  baselined, make the same mistake in another file, and the build stays green. Of the floor's
  rules, `no-empty-bodies` was probed, through a hand-built builder with the preset's rule id
  rather than through the preset. It ships at `warn`, so it fails a build only when an adopter
  raises it to error.
- **Origin:** enforcement review of [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md)'s refresh, 2026-10-05, which widened a
  six-producer probe into this class.
- **Reported:** 2026-10-05
- **Placement (2026-10-20):** owned by [plan 0532](../plans/0532-a-baseline-entry-matches-only-the-file-it-was-written-for.md), the Phase 2 build split from [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md), which fixes and
  closes this record. It cannot go Ready until [spike 0395](../spikes/0395-what-an-accepted-entry-without-a-file-does-under-per-file-grouping.md) decides the `accepted` half.

## Symptom

A baseline entry is a hash of `rule::subject`. For a finding with no `identity`, the subject
is `element::message`. **The file is not in it.** So a finding whose element and message do
not spell out its path has one baseline entry for every file it can occur in.

Each probe ran a rule twice. Run 1 has the finding in `src/a/…` and writes the baseline.
Run 2 has `a` fixed and the same finding in `src/b/…`, and then asks whether `b` is reported.
Measured on 2026-10-05 in throwaway worktrees of `main` at `9423420`. The probe sources were not
kept in the repo; the red tests in Verification replace them. **`b` was not reported in any of
these twelve:**

| condition                                                                                                                              | where the two files share |
| -------------------------------------------------------------------------------------------------------------------------------------- | ------------------------- |
| `notHaveDefaultExport`, `haveDefaultExport`                                                                                            | basename `index.ts`       |
| `moduleContain`, and `moduleUseInsteadOf`'s missing-good half                                                                          | basename `index.ts`       |
| `haveNoUnusedExports`, `beImported` ([bug 0159](./0159-violation-identities-collide-across-distinct-findings.md)), `onlyBeImportedVia` | basename `index.ts`       |
| `haveMatchingCounterpart`, `haveConsistentExports`                                                                                     | basename `index.ts`       |
| `classes().should().extend('Base')`                                                                                                    | class name `Svc`          |
| `functions().should().beExported()`                                                                                                    | function name `handle`    |
| `recommended`'s `no-empty-bodies` condition (`functionNotHaveEmptyBody`)                                                               | function name `noop`      |

The controls carry an identity that names the path: `moduleNotContain` and `haveMaxExports`.
Both report `b`, plus one stale-baseline finding for the entry that matched nothing.

The list above is what was probed; it is not a census. The defect is in the shared
derivation, so every producer that leaves `identity` unset is exposed whenever its element
and message can repeat across files.

**Added 2026-12-30: still so as released, and the Python dialect is not.** On `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm), `functions(p).….should().beExported()` over
two files: `helper` of `a.ts` is baselined, then mended, and a `helper` of `b.ts` makes the same mistake. `eess-ts check --baseline` is green, exit 0,
and its summary does not say that an entry held anything back (which [proposal 040](../proposals/040-a-run-says-what-its-baseline-holds-in-every-format.md)
asks for). eess-py 1.1.2 (`eess` 1.2.0, from PyPI) does the same steps with `have_type_hints()` and is red: "matched 0 of its 1 entry against 1 finding(s) in this run", and among
the reasons it lists, "this baseline knows a finding by its file" ([plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md)).
So option E is what one host of the family does already.

## Root cause

At the native cutover baseline and accepted-list matching are eess-kernel-native's
(crates/eess-kernel-native/src/baseline.rs `is_known`/`known_by`, about lines 664-680, matching the
hash alone; `subject_of` in violation.rs, about line 476, has no file); the cited lines of
packages/core/src/violation.ts, packages/ts/src/helpers/baseline.ts and core/terminal-builder.ts are
gone or calls into it. The fix goes there with
[plan 0532](../plans/0532-a-baseline-entry-matches-only-the-file-it-was-written-for.md)'s file check.

- `packages/core/src/violation.ts` lines 228-230 at 8595143 — `subjectOf` returns
  `violation.identity ?? \`${violation.element}::${violation.message}\``.
- `packages/ts/src/helpers/baseline.ts` lines 237-248 at 8595143 hashes `rule::subjectOf(v)`.
- `packages/core/src/baseline.ts` lines 122-135 at 8595143 on `91b420a` was a second `hashViolation` with its own
  copy of the same fallback. [Bug 0389](./fixed/0389-an-accepted-warning-list-holds-the-authors-absolute-paths.md) routed both hashes through `portableSubjectOf`, without
  changing their values, so the fallback now has one definition.
- `packages/ts/src/helpers/baseline.ts` line 86 at 8595143 documents the identity as "rule + file + content
  hash". The hash does not implement that, and `isKnown` matches on the hash alone.

The same subject also keys `asSeverity('warn', { accepted })` (`packages/ts/src/core/terminal-builder.ts` line 140 at 8595143, `isAccepted`) and
`disambiguateIdentities`'s grouping (`packages/core/src/violation.ts` line 263 at 8595143), so the same hole is in an accepted
warning list.

## Fix

**Decided 2026-10-06: option E**, measured in [spike 0390](../spikes/0390-a-or-e-where-the-file-enters-a-findings-identity.md) and built by the Phase 2 build plan split from [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md). The baseline matcher also checks the `file` each entry records; that closes the 12 cases. The rest of the design (grouping, every consumer keyed by hash alone, a baseline with no recorded root) is open and laid out for a decision by [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md)'s Phase 2 spike, a record of its own: three review rounds each found a variant greener than today on another path ([spike 0390](../spikes/0390-a-or-e-where-the-file-enters-a-findings-identity.md), "Where this leaves the decision"). Proven so far: an `accepted` list must compare the file too, and the diagnosis must name the file rather than blame an edited rule. _(2026-10-20: the rest was decided in [spike 0394](../spikes/0394-the-phase-2-design-for-a-file-aware-baseline.md)'s Decision, except `accepted`, which is [spike 0395](../spikes/0395-what-an-accepted-entry-without-a-file-does-under-per-file-grouping.md)'s; [plan 0532](../plans/0532-a-baseline-entry-matches-only-the-file-it-was-written-for.md) builds it.)_

The options as they were put:

- **A** — put the root-relative file into the fallback subject (one change, one migration);
- **B** — make `identity` required on every finding;
- **C** — patch producers one at a time and leave a known residual;
- **E** — match on the `file` each baseline entry already stores, as well as the hash.

## Verification

- [ ] a red test per probed shape above, driven through the public builders: fix `a`,
      break `b`, and `b` is reported
- [ ] an `accepted` list written for one file does not accept the same finding in another
- [ ] the diagnosis names the file: no description-change finding when a hash matches in another
      file
- [ ] what a baseline with no recorded root does, decided by the maintainer, and its residual
      named here before this record closes
- [ ] a guard that does not depend on a list of producers, so the next producer cannot
      reopen it
- [ ] the comments at `packages/ts/src/helpers/baseline.ts` line 86 at 8595143 and `packages/core/src/baseline.ts:9`
      say what the hash actually covers
- [ ] `npm run validate` green.

Deferred: none.
