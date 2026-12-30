# Bug 1185: a release that moves the kernel and not eess-py passes `check:release`, and is red ten minutes into CI

## Status

- **State:** Draft. Reproduced by the version step in a clone. No red test is written.
- **Severity:** Low. It costs a round of CI on a release branch, and nothing wrong is published.
- **Origin:** the 1.2.0 release, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

Two pending changesets name the binding, the kernel and eess-ts, all three `minor`, and nothing else.

| what is asked                                                                         | before `npm run version-packages` | after it                                                       |
| ------------------------------------------------------------------------------------- | --------------------------------- | -------------------------------------------------------------- |
| `check:release`                                                                       | green                             | red: eess-crossvalidate is a changed package with no changeset |
| the kernel, and what eess-py asks for                                                 | 1.1.1 and `^1.1.1`                | 1.2.0 and **`^1.1.1`**                                         |
| `test_it_takes_the_kernels_versions_npm_does_…` (`packages/py/tests/test_package.py`) | green                             | **red**: eess-py must ask for `^` the kernel of the tree       |

- **eess-py:** no gate says it. That test is the only one that does, and it runs in the Python job of CI.
- **eess-crossvalidate:** the step raises its peer floors ([RELEASING.md](../../RELEASING.md), step 3a), which changes the package. `check:release` says so, and only once the changesets are consumed, so a new
  changeset and a second version step are needed.

## Root cause

By reading: `changeset version` leaves a dependent alone whose range still takes the new version. `^1.1.1` takes 1.2.0, so eess-py neither moves nor asks for more. `check:release` reads which packages the diff changed;
before the step the diff has changed neither of the two.

## Fix

Not built. To weigh: while changesets are pending, `check:release` asks that one which moves the kernel names eess-py too, and that one which moves a dialect among eess-crossvalidate's peers names eess-crossvalidate.
Step 2 of RELEASING.md says it as well.

## Verification

- [ ] Red test written first: a pending changeset that moves the kernel and names no eess-py, and one that moves eess-ts and names no eess-crossvalidate.

Deferred: none
