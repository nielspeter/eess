# Bug 0982: words a Python author reads that are TypeScript's, or that no test holds

## Status

- **State:** Draft
- **Severity:** Low. Wrong or unpinned wording in a finding that is there either way: nothing passes.
- **Origin:** self-found · the enforcement review of pull requests #438 and #439, its W1, W2 and small findings 1, 4, 5, 7 and 8, for task 82 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-23

## Symptom

**Said in TypeScript's words to a Python author:**

| Said                                                                                      | Python writes                                       | Where                                                                                       |
| ----------------------------------------------------------------------------------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| ``its selector `resideInFile("../docs/**")` is broken``, and `resideInFolder`             | `reside_in_file`                                    | `cardinality_selector_fault_violation` in `native/crates/eess-kernel-native/src/vacuity.rs` |
| "pass `aliases: ['State']` (or `label: 'State'`) … or list this document in `boardFiles`" | `aliases=["State"]`, `label="State"`, `board_files` | `native/crates/eess-md-native/src/ledger.rs`, four sentences                                |
| `pattern("")` is described as `//`                                                        | TypeScript says `/(?:)/`                            | the pattern's text                                                                          |
| `groups[1].values: 'Low' is also in groups[0]`                                            | a value and not syntax, so perhaps right            | `agree_with_folder`                                                                         |

"This finding cannot be suppressed" leaves `.excluding()` out for a rule of eess-md, eess-gherkin and eess-mermaid, which have it: `Words::has("excluding")` asks the table of names the
two languages write differently, and this one they write alike.

**Held by no test, or only by another package's:**

- `host` not sent where the kernel ends a rule of eess-md (`Terminals._terminal`), or a preset (`preset()`): eess-md's own suite stays green, and eess-gherkin's and eess-crossvalidate's go red.
- `comment="<!--"` taken from the host of eess-md or of eess-crossvalidate: every suite stays green, and an author is told to write `# eess-exclude` in a Markdown file.

**A test that reads the shell:** `test_a_report_is_coloured_as_the_authors_terminal_asks` in `packages/core/python/tests/test_reported.py` fails where `NO_COLOR` is set.

## Root cause

The words were changed sentence by sentence, each with a case in `test_md_words.py`, and these had none.

## Fix

Say each through `Words` (`words.step`, `words.option`), as the sentences beside it are, and add a case for each to `CASES` in `packages/md/python/tests/test_md_words.py`, whose list of
TypeScript's names finds the rest. One test there that reads a kernel sentence of a rule, one of a preset, and the comment that opens a waiver holds the second list.

## Verification

- [ ] A case per sentence above in `test_md_words.py`.
- [ ] Each of the three faults of the second list makes eess-md's own suite red.
- [ ] The test of colours passes with `NO_COLOR=1`.
