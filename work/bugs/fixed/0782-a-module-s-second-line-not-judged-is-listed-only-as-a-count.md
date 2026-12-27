# Bug 0782: a module's second line eess-py cannot judge is listed only as a count

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-0782`, after task 42 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Severity:** Medium (Low until 2026-12-22). The rule fails, as it should, but the report leaves findings out, and may say of
  two that differ that one is a repeat of the other. The adopter's review of task 43 measured both, below.
- **Origin:** review · the customer review of tasks 97, 56 and 57 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its F5
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-23

## Symptom

Two lines of one module that eess-py cannot judge under one rule (`__import__(NAME)` at line 193, an aliased `import_module(NAME)` at 195) are reported once: the report shows line 193 and "Reported 2 times in this run under this rule id and subject; listed once.", glued to the message with no full stop, and again at the end of the `Fix:` line. Line 195 appears nowhere.

**What the adopter's review of task 43 found** (2026-12-22):

- `import yaml`, `import toml` and `import redis` in one module, none of them installed: `eess check` and `--format json` show one
  finding, and `.check()` under pytest shows three. Clearing them took three failing runs.
- The note has no full stop before it, and is there twice: "holds `yaml` Reported 3 times in this run under this rule id and
  subject; listed once."
- It can be false. For `have_decorator("functools.cachd")` "Reported 2 times" folds two findings that differ, the misspelt name and
  "examined zero units"; the second shows only once the first is dealt with.

## Root cause

The run's fold of configuration findings (`dedupe_config_findings`, `native/crates/eess-kernel-native/src/dedupe.rs`) took two for
one by the file, the rule's id and the subject. A cause that nothing suppresses is a configuration finding there, and a rule keeps
its causes apart by their line and their words (`undecided_violations`, as
[ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) rule 5 asks). So the run folded what the rule had kept apart, listed the first and said of it that it was reported again.

## Fix

Two are one where a reader could not tell them apart: the file, the rule and the subject, **and the line, the message and the
remedy**. What the fold is for still folds, for it says the same words of one place: a preset that writes one wrong option into many
rules, a walk that gave up under every rule. The change can only list more, and no verdict changes with it: a run with a
configuration finding is red before and after.

**By dialect**, measured with the key before it was built. One recorded answer changes, the kernel's own call
(`dedupeConfigFindings` of a finding "first seen" and one "second seen"), and is a decided answer. The 61 rule files and the 2
host scenarios of eess-ts that hold the note say what they said, and no recorded run of another dialect folds. On four public
projects, five rules each, all 667 findings that the fold hid from eess-py's authors differ from the one shown: attrs lists 36
for 15, flask-admin 179 for 47, fastapi 1,069 for 604, freqtrade 102 for 53.

**Which finding is listed is said by the kernel, not looked for again.** The seam answers `dedupeConfigFindings` with places in what
it was given, and looked for each listed finding by the rule, the subject and the file alone, the key this record replaces. Once the
kernel listed two of one key, a finding told again before another that differs took the other's place: of A, A and B the caller got A
twice, and B was neither listed nor counted. Found by the review of #446 (its B1) before the merge, and never released. The kernel
now says each one's place (`listed`) and the seam relays it. A run was never affected: it takes the kernel's own list.

**Left as it is: the note's form**, no full stop before it where the message has none, and the note again in the `Fix:`. It is every
dialect's, a full stop would change 11 recorded answers, and none of the findings above carries the note any more.

Not taken: one finding that lists every line, for a finding has one line in JSON and in GitHub's annotations, and three packages are
three to install; and a subject that names its cause, producer by producer, which the next producer can forget.

## Verification

- [x] Red first, through `eess check` in the terminal and in JSON: `test_each_import_that_cannot_be_judged_is_in_the_report`
      (`packages/py/tests/test_cli.py`), three packages that one module imports and nothing holds.
- [x] The kernel's own tests, for the line, the message and the remedy each (`dedupe.rs`, and
      `packages/core/tests/dedupe-config-findings.test.ts`), and a row of the matrix for each (`told again:`).
- [x] [Bug 0621](./0621-the-collapse-merges-two-causes-reported-on-one-line.md)'s reproduction through eess-md, and part 2 of
      [bug 0420](../0420-a-failed-code-block-parse-is-misdescribed-by-the-kernel.md)'s, which stays open for its part 1.
- [x] Red first at both doors, for each part of the key and in every order of two findings: the seam's
      `each_configuration_finding_listed_is_named_by_its_own_place`, and `packages/core/tests/dedupe-config-findings.test.ts`; two rows more
      (`told again:`), one for the kernel's place and one for the seam's.
- [x] The one recorded answer that changes is decided, under this record (`native/conformance/cases/kernel/decided.json`).

Deferred: none
