# Bug 0678: six published CHANGELOG links point at [bug 0190](./fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md)'s old path

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230; no red test yet. Record only.
- **Severity:** Low — no gate is wrong about code. A reader of a published changelog (npm, GitHub)
  follows a link to a 404. Nothing reports it, because the links are absolute URLs to this repository and
  sit outside `check:corpus`'s roots.
- **Origin:** self-found · the product and enforcement lenses of a proposal review in PR #353 (2026-12-02); reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

Each package's CHANGELOG cites [bug 0190](./fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md) as
`https://github.com/nielspeter/eess/blob/main/work/bugs/0190-the-preset-constructs-nothing-finding-cannot-fire.md`.
The record now lives at `work/bugs/fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md`, so
all six links are dead: `packages/core/CHANGELOG.md:605`, `packages/crossvalidate/CHANGELOG.md:581`,
`packages/gherkin/CHANGELOG.md:380`, `packages/md/CHANGELOG.md:1034`,
`packages/mermaid/CHANGELOG.md:641`, `packages/ts/CHANGELOG.md:1888`.

## Reproduction

From the root of an eess checkout:

```bash
grep -n "work/bugs/0190-" packages/*/CHANGELOG.md
ls work/bugs/0190-* 2>/dev/null || echo "no such file: the record is in work/bugs/fixed/"
```

Measured across every tracked Markdown file: 138 absolute links to this repository's own files, 8 whose
path does not exist, 6 of them these. The other two are not links: a path inside a code span ([plan 0100](../plans/0100-publish-the-fold-retire-ts-archunit.md))
and a fixture's example URL ([spike 0540](../spikes/0540-one-join-over-every-source.md)).

## Root cause

Moving a record to its done folder repairs relative links (`check:corpus` resolves them), but an absolute
URL to the repository is read as external, so the move leaves it behind. The package CHANGELOGs use the
absolute form because npm renders them without resolving relative links.

## Fix

Not designed. The six links can be rewritten to the new path, though a published version's CHANGELOG on
npm keeps the dead link until the next release. A check that resolves the repository's own hosted URLs would have caught it; that is design, not this bug.

## Verification

- [ ] The six links name the record's current path.
- [ ] `npm run validate` green.

Deferred: none
