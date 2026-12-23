# Bug 0989: after the process moves, a corpus's relative `file` names another folder's file

## Status

- **State:** Draft — measured on `eess-ts-bug-0971` (the fix of
  [bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)), 2026-12-23;
  no red test, not fixed.
- **Severity:** Low — the verdict is right; the path a finding carries leads to the wrong file, or to none,
  for a reader who stands in another folder than the corpus was made in.
- **Origin:** the enforcement review of pull request #443
  ([bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)), its S2.
- **Reported:** 2026-12-23

## Symptom

A corpus made with a relative `cwd` gives findings whose `file` is relative, as written under that `cwd`. After
`process.chdir()` the rule is still judged over the corpus of the folder it was made in, rightly, and the `file`
is unchanged: read from where the process stands, it names that folder's file. Folder `a` holds `docs/x.md`
with a broken link, `b` a clean `docs/x.md`; the corpus and the rule are made in `a`:

| made in `a`                                                             | `file`, judged in `a`   | `file`, judged in `b`                  |
| ----------------------------------------------------------------------- | ----------------------- | -------------------------------------- |
| `links(corpus({ roots: ['**'], cwd: 'docs' }))`, internal, `.resolve()` | `docs/x.md`             | `docs/x.md`, which is `b`'s clean file |
| the same over `corpus({ roots: ['docs/*.md'], cwd: '.' })`              | `./docs/x.md`           | `./docs/x.md`, the same                |
| the same over `corpus({ roots: ['docs/*.md'] })`                        | absolute, of `a`'s file | absolute, of `a`'s file: right         |
| `adrCitationsResolve(corpus({ roots: ['docs/adr/**'] }), project)`      | `docs/adr/001-x.md`     | `docs/adr/001-x.md`, which is `b`'s    |
| `adrCitationsResolve` over the same corpus with `cwd: '.'`              | `docs/adr/001-x.md`     | `docs/adr/001-x.md`, the same          |

The terminal shows that path, so it sends the reader to a clean file in the folder they stand in.
[Bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md) gave
eess-gherkin and eess-mermaid a path that leads back (`../a/g/x.feature`, `../a/d.mmd`); eess-md was left.

## Reproduction

In one process: `process.chdir(a)`, make the corpus and the rule of a row above, `process.chdir(b)`, read
`rule.violations().map((v) => v.file)` (for the binding, `{ report: 'return' }`).

## Root cause

Two places, neither the one [bug 0971](./fixed/0971-a-rule-answers-for-another-folder-after-the-process-changes-folder.md)
changed:

- eess-md's own rules are judged over the corpus the engine holds since `corpus()` read it
  (`packages/md/src/corpus.ts:116`), with its root as given. The kernel's rule for a recorded call
  (`packages/core/src/native-seam.ts:75`: its paths are written from where the process stands) is never asked:
  no call is made again.
- `adrCitationsResolve` writes a finding's `file` from the corpus's root, with no `cwd` too: its path is
  relative in the folder the corpus was made in as well.

## Fix

Not built, not decided. To settle: whether a corpus's findings are written from where the process stands when
the rule is judged (the engine holds the root; the host knows both folders), and whether a binding's `file` for
a corpus made with no `cwd` is absolute, as eess-md's own is. Either changes a `file` an adopter may read, and
the second changes it in the making folder, so recorded answers move.

## Verification

- [ ] Red test written first: each row of the table, `file` read after the change of folder.
- [ ] The `file` of every row is unchanged while the process stands in the folder the corpus was made in, or
      the change is a decided answer.

Deferred: none
