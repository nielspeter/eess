# Plan 0682: md: a link to the repository's own hosted file is resolved

## Status

- **State:** Draft — the design is the proposal's, with its review's conditions (Review, 2026-12-02) as
  the floor; not frozen.
- **Implements:** [proposal 030](../proposals/030-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md)
- **Priority:** Medium — a link written as the repository's own hosted URL is never checked: inside
  `check:corpus`'s roots this repository holds 37 (`docs/` 33, `work/` 4, measured 2026-12-02). The six dead
  links in the package CHANGELOGs are outside them, and belong to the shipped-links test ([bug 0678](../bugs/0678-six-published-changelog-links-point-at-bug-0190s-old-path.md)).
- **Effort:** Medium. One classifier in eess-md, a corpus option, three guards and the autofix; an eess-md
  minor.
- **Created:** 2026-12-02
- **Accepted:** by the coordinator on the maintainer's delegation, 2026-12-02 ("you decide"), on a
  unanimous review; recorded so it can be overruled.
- **Decided on the review, each overrulable:**
  - The option is on the corpus: `corpus({ ownUrls: [{ prefix, refs }] })`, e.g.
    `{ prefix: 'https://github.com/acme/notes/', refs: ['main'] }`. No default; `package.json` is not
    read ([ADR-022](../../adr/022-eess-mds-root-fixes-no-documents-shape.md)).
  - The whole prefix compares case-insensitively; the path after `<blob|tree>/<ref>/` compares exactly.
  - Refs are declared, per prefix (the review's condition).
  - One classifier, `packages/md/src/model/external.ts` (it exists, holding `EXTERNAL_RE`, and is extended), applied after the cached walk in `linksOf`,
    `mentions()` and `resolveLink`, so a verdict never depends on which corpus was built first. The two
    parse-deciding sites stay syntactic, stated.
  - A hosted link resolves exactly as written: no `tryExtensions`, no `rootDir` fallback, its fragment
    judged by GitHub's anchor rule. `/tree/` reads through the `directory` kind.
  - A declared prefix that matches no link refuses at load with `ArchConfigError`, as a dead corpus root
    does; a corpus with no hosted links yet does not declare one.
  - Near misses are reported: `http:`, `www.`, `/tree/` used for a file and `/blob/` for a directory.
  - The moved-link autofix keeps prefix and ref and changes only the path.
- **Chosen by the coordinator** (the review called it "a product choice" and left it open; [proposal 030](../proposals/030-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md)'s
  open question 1), overrulable: a link under a declared prefix whose ref is not declared is reported as one
  the link rule cannot judge, through the existing unread-link mechanism, so a commit permalink under the
  prefix is a finding its author resolves by declaring the ref or writing the link another way. No
  amendment to [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md), and no new `LinkTarget` kind (that would widen a published union).

## Problem

eess-md decides a link with a scheme is external before reading anything else, so
`links().that().areInternal().should().resolve()` never looks at
`https://github.com/<owner>/<repo>/blob/main/adr/0001-x.md`. Callers write the mapping by hand (this
repository's `OWN_URL`, `scripts/check-corpus.mjs:1599`; eess's own example), and npm renders a package's
README without resolving relative links, so the absolute form is the only one that works there.

**One mechanism, not two.** The shipped READMEs' absolute links are already checked by
`packages/ts/tests/docs/shipped-links.test.ts`, and [bug 0678](../bugs/0678-six-published-changelog-links-point-at-bug-0190s-old-path.md) widens that test to the
CHANGELOGs. This plan does not add a second check of the same fact: it makes the corpus read hosted links
where `check:corpus` and adopters' link rules already look, and it either replaces the shipped-links test's
own URL handling with `ownUrls` or states why both stay. Decided when this plan is frozen.

## Phases

1. **The classifier and the option.** `ownUrls` on `CorpusOptions` and `CorpusInternals`; `external.ts`
   applied in `linksOf`, `mentions()` and `resolveLink`; `MdLink.ref`. A hosted link with a declared ref
   resolves exactly as written. `MdLink.external`, `areInternal()` and `areExternal()` change meaning for
   hosted links, stated in the docs and the changeset.
2. **The guards.** Undeclared ref as cannot-judge; dead prefix at load; near misses; the autofix keeping
   prefix and ref.
3. **Docs and dogfood.** `docs/markdown.md` and the md README; this repository's corpus declares its own
   prefix, replacing the hand mapping where it serves links.

## Files changed

- `packages/md/src/model/external.ts` (extended), `packages/md/src/model/links.ts`,
  `packages/md/src/model/mentions.ts`, `packages/md/src/model/resolve-link.ts`, `packages/md/src/corpus.ts`
- `packages/md/tests/` (one file per guard), `examples/md/` (one example)
- `packages/ts/tests/docs/shipped-links.test.ts` (if its URL handling moves to `ownUrls`)
- `docs/markdown.md`, `packages/md/README.md`, a changeset for `@nielspeter/eess-md` (minor)
- `scripts/check-nonvacuity.mjs` (rows), `scripts/check-corpus.mjs` (dogfood)

## Test inventory

Each asserts its own finding at the link's line, beside an ordinary internal link, so the generic
zero-examined floor cannot stand in for it:

- a hosted link to a missing file reds; to an existing file passes;
- `NielsPeter/eess` under a lowercase prefix is read; another owner stays external;
- `/adr/0001-x` (no extension) reds where `tryExtensions` would have resolved it;
- an undeclared ref is reported cannot-judge, unsuppressable;
- a prefix matching no link refuses at load;
- `http:`, `www.`, `/tree/` used for a file and `/blob/` for a directory are near misses;
- the autofix rewrites only the path;
- `links()` and `mentions()` agree on a hosted link.

Non-vacuity: four sabotage rows (drop the classifier; drop the dead-prefix refusal; drop the ref check;
let the resolver's fallbacks apply), each turning its fixture green.

## Out of scope

Checking a file at a ref other than the working tree's; links to other repositories; reading the host's
API.

## Progress

- [ ] Phase 1: the classifier and the option.
- [ ] Phase 2: the guards.
- [ ] Phase 3: docs and dogfood.
