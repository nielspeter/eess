# Bug 0981: an exclusion by file matches in one host language only

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-dialects-followup`, for task 82 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Severity:** Medium. An exclusion written as the documentation shows it did nothing in Python. Where it covers every finding of a rule, `.warn()` raises in TypeScript and returned in Python. Not a pass: the findings stayed.
- **Origin:** self-found · the enforcement review of pull requests #438 and #439, its C1
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

Over `g/dup.feature`, whose two scenarios have one title:

```python
rule = scenarios(features(roots=["**/*.feature"], cwd="g")).should().have_unique_titles()
[one.file for one in rule.violations()]     # ['/home/…/g/dup.feature']; TypeScript: ['g/dup.feature']
rule.excluding("g/dup.feature").warn()      # returns, and says the exclusion is unused; TypeScript raises: it suppressed every finding
```

The same of `corpus(cwd="docs")` in eess-md and of `scenario_citations_resolve()`.

## Reproduction

`test_a_file_is_named_as_typescript_names_it` in `packages/gherkin/python/tests/test_gherkin.py`, `packages/md/python/tests/test_md_judged.py` and
`packages/crossvalidate/python/tests/test_crossvalidate.py`: each way to write `cwd` (`g`, `./g/`, `.`, an empty one, `../tests/g`, a whole path, none), with the file TypeScript's own
package says for it. Those with a relative `cwd` were red.

## Root cause

A value of Python keeps the folder it was read from ([bug 0965](./0965-an-eess-py-rule-follows-the-process-to-another-folder.md)), so its plan names that folder whole, and the engine
says each file under it. In TypeScript the plan holds `cwd` as it was written.

## Fix

TypeScript's rule, one value at a time (its record is 0971, on `main`): each value keeps the folder the process stood in as it was made (`Value` in
`packages/core/python/src/eess/_values.py`). While the process stands there, the plan says the path as its author wrote it, and the engine reads it from the request's `cwd` and names
each file by it. From another folder the plan says it from there, `../a/docs`, so the same files are judged, `file` leads to them, and an exclusion by the old name is said to be unused.

eess-md's engine holds a corpus from its loading on, and in Python by its whole path: what a rule reads beside the corpus, such as the file a pointer names, is read by that path wherever
the process stands. So the file of its findings is named afterwards (`Corpus.named()` in `packages/md/python/src/eess_md/_runtime.py`), by the `cwd` of the corpus the rule is about.

The first form of this fix named a finding's file by any folder of the plan. In a rule over a corpus with no `cwd` that reads the words of another one with `cwd="."`, an exclusion by the
relative name then matched in Python and not in TypeScript, and `.expect_all_excluded().check()` passed. The second review of the branch found it.

The kernel reads a finding's file for the comments that waive it. A `file` that is a relative path was read from where the process stood at that moment. It is read from the request's
`cwd` now (`DiskWaivers::in_folder` in `native/crates/eess-kernel-native/src/filters.rs`), so a thread that moves the process meanwhile cannot bring another folder's waiver into it.

A diagram of eess-mermaid is named by the path its author wrote. After the process moved, Python's report showed that path as it was, which names another file there or none: it is
`../docs/architecture.mmd` now, as in TypeScript.

## Verification

- [x] The three tests above, and `test_a_waiver_is_read_in_the_folder_a_rule_is_judged_from` in `packages/md/python/tests/test_md_judged.py`, which moves the process to a folder whose
      file of the same name waives the finding. Without the kernel's half `.check()` passes there.
- [x] Two values in one rule: `test_a_file_is_named_by_its_own_corpus_and_not_by_one_whose_words_a_rule_reads` in `packages/md/python/tests/test_md_judged.py`, six pairs with
      TypeScript's `file` for each, two of them red under the first form; and the three `cwd` of the features beside each of the corpus in
      `packages/crossvalidate/python/tests/test_crossvalidate.py`.
- [x] In Rust: `a_relative_file_is_read_in_the_folder_it_is_said_from` and `a_waiver_is_read_from_the_folder_the_request_names`.
