# Proposal 030 — md: a link to the repository's own hosted file is resolved

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)
(its ask D) on 2026-12-02, carrying that review's findings; not yet reviewed on its own.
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
repository's `scripts/check-corpus.mjs` (`OWN_URL`, `scripts/check-corpus.mjs:1599`).

## Evidence

Measured 2026-12-02 on `main` with `corpusFromText`:

- The hosted URL resolves as `{ kind: 'external' }`, decided before anything else
  (`packages/md/src/model/resolve-link.ts:419`). Rewritten by the caller to `/adr/0001-x.md`, it
  resolves to the file.
- Whether a link is external is decided once, on the link model (`packages/md/src/model/links.ts:43`),
  and `areInternal()` filters on it before anything is resolved (`packages/md/src/builders/links.ts:84`). So a mapping
  added to the resolver alone leaves the documented rule blind ([proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review, architect).
- A resolver option whose prefix is mistyped would leave every hosted URL external, and `resolve()`
  passes them: measured, 2 links examined, 0 findings ([proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s review, enforcement).

## Proposed API

A corpus option, read where `external` is decided:

```ts
corpus({ roots: ['**/*.md'], hostedAt: ['https://github.com/acme/notes/blob/'] })
```

A link whose URL starts with a listed prefix, at a path boundary, is internal: the segment after the
prefix is its ref, the rest its repository path. `MdLink` gains `ref?: string`. The documented rule
then judges it like any internal link. The prefix is plain text, with no knowledge of any host.

## Alternatives considered

- **An option on `resolveLink` only.** Fails open, as measured: the documented rule never reaches it.
- **Keep the documented recipe.** It cannot report the ref, and a mistyped pattern in it is silent.

## Acceptance criteria

- **A dead prefix is a finding.** A listed prefix that matches no link in the corpus is a failing,
  unsuppressable finding naming the prefix, not a warning: an unused exclusion is only a stderr line
  (`packages/core/src/execute-rule.ts:86-93`), and that is the failure this must not copy.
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
