# Bug 1117: the pages on `main` describe what the released Python packages do not have

## Status

- **State:** Draft. Read on 2026-12-28: `packages/py/README.md` and `docs/python.md` on `main`, against eess-py 1.0.0 as installed from PyPI.
- **Severity:** Low. Documentation, and no defect of the code: the branch is ahead of the release, as it should be. The pages do not say so, and they are what a reader of the repository and of the package's page is sent to.
- **Origin:** inbound · the trial of eess-py 1.0.0 on the first Python adopter, 2026-12-28 (29 rules written from its decision records, compared with another import checker over planted violations), and the second Python adopter before it, which asked the same of `not_()`; checked here
- **Reported:** 2026-12-28

## Symptom

- `packages/py/README.md:252` on `main`: "Predicates of yours are combined by `and_()`, `or_()` and `not_()`", and
  `docs/python.md` has a section with an example of them. eess-py 1.0.0 exports none of the three
  (`hasattr(eess_py, "not_")` is false). An author who writes the page's example gets Python's `ImportError`.
- The adopter named a second one, a rule's `select()` in eess-md's Python builders, which eess-md 1.0.6 does not have.
  It was not found on `main`'s Python page here, and is not claimed.

The README knows that the branch may be ahead of the release: `packages/py/README.md:25` speaks of "a build that is
newer than the last release" and how to install one. Nothing on either page says of a thing it describes which release
first has it. The release's own page (the tag) is right, and is not where a link from the package or a search lands.

## Reproduction

```bash
uv venv -q --python 3.13 && uv pip install -q --link-mode=copy --no-cache eess-py==1.0.0
.venv/bin/python -c "import eess_py; print([name for name in ('and_', 'or_', 'not_') if hasattr(eess_py, name)])"   # []
```

## Root cause

A page is written with the change that builds what it describes, which is right for the repository and wrong for a
reader who holds the last release. The packages' pages on the registry link the repository's default branch.

## Fix

Not written. One of: the Python pages say, where a thing is newer than the last release, since which version it is
there (as a changelog does), and a release strikes the notes it has caught up with; or the packages' links lead to the
pages of their own tag.

**It waits on one decision, for every package:** how a page on `main` says which release first has a thing. That is the
releaser's, and is asked at the next release. This record cannot close before it is made.

## Verification

- [ ] The decision is made at a release and written here.
- [ ] A reader of the page that a released package links to is not shown what that release lacks, or is told since which version it is there.

Deferred: none
