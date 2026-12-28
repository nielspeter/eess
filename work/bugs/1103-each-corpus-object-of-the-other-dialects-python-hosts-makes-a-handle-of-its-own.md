# Bug 1103: each corpus object of the other dialects' Python hosts makes a handle of its own

## Status

- **State:** Draft. Read from the code; not measured.
- **Severity:** Low, as far as it is known: a cost, never a verdict, and how large is not measured. Where two rule files
  of one `eess check` each make the same corpus, set of features or diagram, it is read once for each.
- **Origin:** self-found, fixing
  [bug 1083](./fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md), which is the same in
  eess-py and is measured there.
- **Reported:** 2026-12-28

## Symptom

Not seen in use, and not measured. Read from the code at 69a41c1c: the Python host of each other dialect keeps its engine
handle on the object the author's rule file makes, and makes it where none is kept:

- `packages/md/python/src/eess_md/_runtime.py:134`
- `packages/gherkin/python/src/eess_gherkin/_runtime.py:58`
- `packages/mermaid/python/src/eess_mermaid/_runtime.py:67`
- `packages/crossvalidate/python/src/eess_crossvalidate/_runtime.py:97`

`eess check` loads each rule file as a module of its own and forgets what it imported from its own folder after each, so
two rule files that write `corpus("docs/**")` alike, or import one from a helper, hold two objects and two handles. In
eess-py that cost a second read of the whole project for each rule file: 4.2 s for 2.1 s on 3,001 files.

## Root cause

The one [bug 1083](./fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md) names: a handle
belongs to the object, and the command leaves no way to share the object.

## Fix

Not built. To be measured first: what a Markdown corpus, a set of features and a diagram cost to read a second time, on a
corpus of a real size, and whether eess-md's engine already answers a second handle from what the first parsed (its
parses are kept by their text, not by a handle). Where it is felt, the way is eess-py's: within one run the handle is the
run's (`kept_in_run`), asked of the run each time and never kept on the object.

## Verification

- [ ] Measured: two rule files of one corpus against one, for each of the four hosts.
- [ ] Where it is built: a run of two rule files reads the corpus once, and nothing of the run is held after it.
