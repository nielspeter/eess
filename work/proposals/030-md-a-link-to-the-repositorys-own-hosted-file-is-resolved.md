# Proposal 030 — md: a link to the repository's own hosted file is resolved

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md) (its ask D) on 2026-12-02; reviewed the same day (Ship with changes); [plan 0682](../plans/0682-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md) implements it.
**Priority:** Medium — a link written as the repository's own hosted URL is never checked: it is read
as external, so a renamed or deleted file behind it passes every link rule.
**Origin:** inbound · consuming project, 2026-12-02 (through [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)), and self-found: this
repository writes the same mapping by hand.
**Affects:** `@nielspeter/eess-md` (the link model, `resolveLink`).

## Problem

A Markdown link to `https://github.com/<owner>/<repo>/blob/<ref>/adr/0001-x.md` names a file in the
repository, but eess-md reads it as external, and the documented link rule,
`links().that().areInternal().should().resolve()`, never looks at it. Callers who want it checked
write the mapping by hand: eess's own example
(`examples/md/a-link-names-the-record-it-mentions.test.ts`), an adopter's corpus check, and this
repository's `scripts/check-corpus.mjs` (`OWN_URL`, `scripts/check-corpus.mjs:1618`).

## Evidence

Measured 2026-12-02 on `main` with `corpusFromText`:

- The hosted URL resolves as `{ kind: 'external' }`, decided before anything else
  (`packages/md/src/model/resolve-link.ts` line 419 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/resolve.rs`)). Rewritten by the caller to `/adr/0001-x.md`, it
  resolves to the file.
- Whether a link is external is decided once, on the link model (`packages/md/src/model/links.ts:23`),
  and `areInternal()` filters on it before anything is resolved (`packages/md/src/builders/links.ts` line 84 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/link_rule.rs`)). So a mapping
  added to the resolver alone leaves the documented rule blind ([proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review, architect).

> **Corrected in review, 2026-12-02:** not decided once: line 23 only declares the field, and `EXTERNAL_RE` is applied at six or seven sites (see the Review).

- A resolver option whose prefix is mistyped would leave every hosted URL external, and `resolve()`
  passes them: measured, 2 links examined, 0 findings ([proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review, enforcement).

> **Corrected in review, 2026-12-02:** 2 examined is `links(c).should().resolve()`; with `.areInternal()` it is 1 examined, 0 findings.

## Proposed API

A corpus option, read where `external` is decided:

```ts
corpus({ roots: ['**/*.md'], hostedAt: ['https://github.com/acme/notes/blob/'] })
```

A link whose URL starts with a listed prefix, at a path boundary, is internal: the segment after the
prefix is its ref, the rest its repository path. `MdLink` gains `ref?: string`. The documented rule
then judges it like any internal link. The prefix is plain text, with no knowledge of any host.

> **Corrected in review, 2026-12-02:** a plain-text prefix compared exactly misses `NielsPeter/eess` against a lowercase prefix, and declares no ref; the review requires the whole prefix compared case-insensitively and refs declared per prefix (see the Review and [plan 0682](../plans/0682-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md)).

## Alternatives considered

- **An option on `resolveLink` only.** Fails open, as measured: the documented rule never reaches it.
- **Keep the documented recipe.** It cannot report the ref, and a mistyped pattern in it is silent.

## Acceptance criteria

- **A dead prefix is a finding.** A listed prefix that matches no link in the corpus is a failing,
  unsuppressable finding naming the prefix, not a warning: an unused exclusion is only a stderr line
  (`packages/core/src/execute-rule.ts` lines 86-93 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/terminal.rs`)), and that is the failure this must not copy.
- A hosted link to a file that does not exist reds at the link's line; one to a file that exists
  passes.
- A URL under another owner, or one that matches the prefix only without a path boundary
  (`…/notes-fork/…`), stays external.
- Case: the host compares case-insensitively and the path as the repository does; stated and pinned.
- `http`, `/tree/`, a raw-content host, `?plain=1` and a `#L3` fragment each have a stated reading, and
  a ref containing `/` either parses or is reported as one it cannot read.
- A ref that is not the working tree's (a commit, another branch) is reported as one the link rule
  cannot judge, through [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)'s
  mechanism, never judged against the working tree and never silently passed.
- Non-vacuity: a fixture-tier row with a sabotage that drops the prefix reading, red on the
  dead-file case; tier stated (Tier 1, standing in for a hosted fact only on the working tree's ref).

## Open questions

1. **Refs other than the working tree's:** extending [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)'s "cannot judge" from predicates to link
   targets is an amendment to that ADR, and the maintainer's.
2. Whether `hostedAt` lives on the corpus (one place, every rule) or on each link rule.

## Scope

In: links whose URL names a file in this repository under a declared prefix. Out: checking the file
at another ref (that needs the hosting service); links to other repositories.

## Review — 2026-12-02

**Ruling: Ship with changes**

Reviewed by the architect, product and enforcement lenses; all three recommend this ruling. Placement
holds: eess-md, not the kernel, and the need is real and generic. The lenses measured 134 links to this
repository's own hosted URL across its Markdown, 14 written with a different owner case, and 6 that are
dead today, all in published package CHANGELOGs, outside `check:corpus`'s roots. Worth building: npm
renders READMEs and CHANGELOGs without resolving relative links, so the absolute form is the one place
it is needed and nothing checks it. The changes are all to the Proposed API and criteria; none needs a
new proposal.

> **Corrected after the review, 2026-12-02:** the CHANGELOGs are not published to npm: no package lists
> them in `files`, so only the READMEs ship. And the READMEs' absolute links are already checked, by
> `packages/ts/tests/docs/shipped-links.test.ts`, which leaves the CHANGELOGs out on a premise that no
> longer holds (that they carry no links). Found by PR #354's method review; the six dead links are
> [bug 0678](../bugs/0678-six-published-changelog-links-point-at-bug-0190s-old-path.md), whose fix widens that test.

**Corrections to this record.**

- "Whether a link is external is decided once, on the link model (`packages/md/src/model/links.ts:23`)" is false: line 23
  only declares the field, and `EXTERNAL_RE` is applied at six or seven sites (the link walk, mentions,
  prose, `beLinked`), some cached per parsed tree shared across corpora.
- "2 links examined, 0 findings" was measured with `links(c).should().resolve()`; with `.areInternal()`
  it is 1 examined, 0 findings.

**Critical.**

1. **The working tree's ref cannot be known.** eess-md reads no git state, and CI checks out a detached
   merge commit; `hostedAt: string[]` declares no ref. Either every hosted link becomes "cannot judge"
   or every ref is treated as the working tree, which is the fail-open the criteria forbid. Each prefix
   must declare its refs (`{ prefix, refs: ['main'] }`), which also settles a ref containing `/`.
2. **A link broken on GitHub would pass.** Judged "like any internal link", a hosted link gets the
   resolver's fallbacks: measured, `tryExtensions` and the `rootDir` fallback resolve paths that are 404s
   on GitHub, and this repository's own `SITE_OPTS` sets both over `docs/`. A hosted link must resolve
   exactly as written, its fragment by GitHub's anchor rule.
3. **The case rule reopens the fail-open.** Comparing the path exactly misses `NielsPeter/eess` against a
   lowercase prefix (14 of 134 here), and the dead-prefix guard stays quiet because other links match.
   Compare the whole prefix case-insensitively, and report near misses (`http`, `www.`, `/tree/`).

**Important.**

- **One classifier, applied after the walk,** in `linksOf`, `mentions()` and `resolveLink`, with the
  prefixes on the corpus. Applying it inside the cached walk makes a verdict depend on which corpus was
  built first, and applying it to `links()` alone leaves the mention join (both cited callers) unserved
  and reopens [bug 0565](../bugs/fixed/0565-the-front-matter-guard-keeps-its-own-external-url-test.md)'s links/mentions disagreement. The parse-deciding sites stay syntactic, stated.
- **The dead-prefix guard needs a home:** refused at load with `ArchConfigError`, as a dead corpus root is
  ([bugs 0465](../bugs/fixed/0465-a-corpus-root-that-matches-no-file-is-dropped-silently.md) and 0499), not a per-rule finding lost through `.select()`; and a stated answer for a corpus
  with no hosted links yet.
- **The autofix must not rewrite a hosted link into a relative one** (`movedLinkFix`,
  `packages/md/src/model/resolve-link.ts` line 505 at 8595143, measured): keep prefix and ref, change only the path, or offer no fix.
- **Published meanings move:** `MdLink.external`, `areInternal()` and `areExternal()` change for hosted
  links; say so. A new `LinkTarget` kind would be **Breaking** (it widens a published union).
- **Open question 1 needs no ADR amendment:** a link condition already reports a target it cannot judge
  (`md/fragment-not-judged`, [bug 0575](../bugs/fixed/0575-a-fragment-the-link-check-cannot-judge-passes.md); unread links as `md/unread-link`). What stays open is a product
  choice: under a declared prefix, a commit permalink would be an unsuppressable finding.
- **Non-vacuity:** each row asserts its own finding at the link's line beside an ordinary internal link,
  since the generic floors red a removed feature anyway; four guards, four sabotage rows.

**Minor.** State the tier as a Tier-1 stand-in for a Tier-3 fact, with its divergences; `/tree/` reads
through the `directory` kind; name `hostedAt` for what it does and say `package.json` is not read
([ADR-022](../../adr/022-eess-mds-root-fixes-no-documents-shape.md)); record the Evidence probes.

**Praise.** The right layer (where `external` is set, not the resolver); a dead prefix fails rather than
warns; one primitive; generic examples; no adopter named.
