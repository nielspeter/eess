# Bug 1066: a pending publisher added without its environment stops the upload halfway

## Status

- **State:** Fixed — 2026-12-28, on the branch `docs-pypi-environment-field`: `RELEASING.md` says to fill in Environment name every time, what an empty one does, how to see it and how to mend it, and each stop of `native/ci/pypi_projects.py` says the field may not be left empty. The limit stays and is said: a release can still stop half uploaded where a publisher lacks the environment, and the remedy is the owner's, on the project's page.
- **Severity:** Medium: no wrong file is published, and the job is red. But a release can stop with some of its projects uploaded and the rest refused, which is what "nothing is uploaded until all seven exist" ([bug 1065](./1065-the-first-pypi-release-counted-on-three-pending-publishers-and-an-answer-a-minute-old.md)) was to prevent, and nothing before the upload says so. Met on TestPyPI, before the release.
- **Origin:** rehearsal · run 52202388421 of `publish-testpypi.yml` on `main` at 1b63a4c5, job `publish-testpypi`, 2026-12-28 ([plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 68)
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

## Symptom

PyPI's form for a pending publisher does not require "Environment name". For five of the seven projects it was left
empty. Every round went through as [bug 1065](./1065-the-first-pypi-release-counted-on-three-pending-publishers-and-an-answer-a-minute-old.md)'s
fix says it should: the exchange accepted, the project made, the next named, and at last "Every project of the release
exists on TestPyPI" green. The upload then failed in the middle, after two projects had been uploaded:

```
403 Invalid API Token: OIDC scoped token is not valid for project 'eess-crossvalidate'
```

## Root cause

A publisher added with no environment is stored as "Environment name: (Any)", and that is another publisher than the
one that names `testpypi`. Both match the job's identity, so the helper's exchange is accepted and makes the project
from the pending "(Any)" publisher. The upload's token is made from one publisher, the one that names the environment,
and is good only for the projects that have that one. The projects made from an "(Any)" publisher have not.

"The project exists" was taken for "this job may upload to it". The simple page, which is what the helper asks, says
the first only.

## Fix

The guide and the message are the whole remedy:

- `RELEASING.md`, "One-time setup on pypi.org": Environment name is filled in every time though the form lets it be
  empty; what an empty one does; that it is seen on each project's page
  (`…/manage/project/<name>/settings/publishing/` says "(Any)"); and that it is mended there, by "Add a new publisher"
  with the environment named, then "Re-run failed jobs", which skips what was uploaded. The promise is said with its
  limit: nothing is uploaded until all seven exist, and a release can still stop half uploaded where a publisher lacks
  its environment.
- Each stop of `native/ci/pypi_projects.py` says, after the environment's name: "the form lets the environment be
  empty, and an upload is refused for a project added so".
- The rehearsal's section of `RELEASING.md` says what the run of 2026-12-28 proved and what it does not.

**The helper does not detect it, and was not made to.** Nothing it can ask without the owner's login shows which
publisher a project has: the simple page answers alike for both. The exchange's answer is a token and nothing beside
it; whether the token's own contents name the projects it is good for was not read, and nothing is built on it.

## Verification

- [x] The remedy as it was done at the rehearsal: a publisher that names the environment added on each of the five
      projects' pages, "Re-run failed jobs", the two projects already there skipped and the rest uploaded (run
      52202388421, green).
- [x] `python3 -I native/ci/test_pypi_projects.py`: every stop's message holds the new words, for the release's
      publisher and the rehearsal's.
- [x] On pypi.org at the first release (tag `v1.0.7`, run 52281399410 of `publish.yml`, 2026-12-28): each of the
      seven pending publishers was added with Environment name `release` and read back on the owner's pending
      publishers page before its round; seven rounds made the seven projects, and the seventh uploaded all ten
      wheels in one go, none refused. `eess-py` 1.0.0 then installed from pypi.org into a clean environment with
      `eess` 1.0.6 and `eess-binding` 1.1.0, and a rule written in Python failed on a violation and passed
      without it.
