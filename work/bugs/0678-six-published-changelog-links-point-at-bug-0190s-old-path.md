# Bug 0678: six CHANGELOG links point at a moved record's old path, and the link test skips CHANGELOGs

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230; no red test yet. Record only.
- **Severity:** Medium — an honesty gap between a stated claim and its mechanism: the shipped-links test
  leaves the CHANGELOGs out because they "carry no links at all", and they now carry 76 links (counted 2026-12-02) to this
  repository's own files, six of them dead. A reader of a package's CHANGELOG on GitHub follows those six
  to a 404. The CHANGELOGs are not shipped to npm (no package lists them in `files`).
- **Origin:** self-found · the product and enforcement lenses of [proposal 030](../proposals/030-md-a-link-to-the-repositorys-own-hosted-file-is-resolved.md)'s review (PR #353)
  (2026-12-02), corrected by PR #354's method review; reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

Each package's CHANGELOG cites [bug 0190](./fixed/0190-the-preset-constructs-nothing-finding-cannot-fire.md)
by the path it had before it moved to `fixed/`:
`https://github.com/nielspeter/eess/blob/main/work/bugs/0190-the-preset-constructs-nothing-finding-cannot-fire.md`.
All six are dead: `packages/core/CHANGELOG.md:605`, `packages/crossvalidate/CHANGELOG.md:581`,
`packages/gherkin/CHANGELOG.md:380`, `packages/md/CHANGELOG.md:1034`,
`packages/mermaid/CHANGELOG.md:641`, `packages/ts/CHANGELOG.md:1888`.

## Reproduction

From the root of an eess checkout:

```bash
grep -n "work/bugs/0190-" packages/*/CHANGELOG.md
ls work/bugs/0190-* 2>/dev/null || echo "no such file: the record is in work/bugs/fixed/"
```

Measured across every tracked Markdown file, matching the owner in any letter case: 138 absolute links to
files in this repository, 8 whose path does not exist, 6 of them these. The other two are not links: a path inside a code span ([plan 0100](../plans/0100-publish-the-fold-retire-ts-archunit.md)) and a
fixture's example URL ([spike 0540](../spikes/0540-one-join-over-every-source.md)).

## Root cause

The test that exists for this hazard, `packages/ts/tests/docs/shipped-links.test.ts`, checks the absolute
links in the files a package ships, and lists only `README.md` (line 39). Its comment gives the reason for
leaving the CHANGELOG out: changesets "generates this package's changelog and it carries no links at all"
(lines 31-37, again at 103-106). That is no longer true: the six CHANGELOGs hold 76 links to this
repository's own files. `check:corpus` does not read them either: its roots exclude the package folders, and
an absolute URL is read as external. Moving a record to its done folder is reported by `check:corpus` for
the relative links it reads, and a person fixes those; the absolute ones are left behind.

## Fix

Not designed. Widening the existing test to read the CHANGELOGs, red first on these six, replaces the stale
premise with a check; the six links then name the record's current path.
[Bug 0180](./0180-the-documentation-site-the-shipped-readmes-link-to-is-404.md) is the same test's other
open question (the documentation site the READMEs link to).

## Verification

- [ ] Red first: the shipped-links test (or a sibling) reads each package's CHANGELOG and reds on the six.
- [ ] Its comment no longer says the CHANGELOG carries no links.
- [ ] It matches the repository's URL prefix in any letter case: three CHANGELOG links write
      `NielsPeter/eess`, and the test's prefix today is case-sensitive.
- [ ] The six links name the record's current path.
- [ ] `npm run validate` green.

Deferred: none
