# Proposal 040 — a run says what its baseline holds, in every format

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed in the kernel's command and in the documents; each ask measured on eess-py 1.0.0 on an invented project; no design spiked.
**Priority:** Medium — a baseline is how a rule is adopted over code that already breaks it. Today nothing tells its owner that it can shrink, and the one number that says what a green rests on is in the terminal's report alone, which is not what CI prints. No false green by eess's own words: A and B are documented limits ([plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md), "Limits"), C is by decision and D is as the file was made.
**Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28 (14 rules, two of them over a baseline of 11 findings, in CI and under pytest: its figures); each ask verified here on an invented project.
**Affects:** the kernel's command and baseline (`native/crates/eess-kernel-native/src/cli.rs`, `native/crates/eess-kernel-native/src/baseline.rs`), so `eess check --baseline` and `eess-ts check --baseline`; the JSON report's `summary`; the github format's log.

## Problem

The adopter's own rule for a baseline is that it is a list of work on its way out: it only shrinks, and a finding in it
is not a thing left unfixed but a thing with a date. eess gives that owner no signal:

- **A.** A finding that was mended stays in the file, and no run says so. The entry then covers the next finding of the
  same text in that file, so what was mended can come back unseen.
- **B.** How many findings the baseline held back is on the terminal's summary line and nowhere else: not in
  `--format json`'s `summary`, not in the github format's log.
- **C.** The github format prints no summary line at all. A green step in GitHub Actions shows neither how many rules
  were judged, nor how many rule files, nor what the baseline held back.
- **D.** `generatedAt` changes at every `eess baseline`, so the committed file has a diff when nothing changed.

A and B are documented as limits ([plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md), "Limits": "A mended finding is not said by `check`, in this host as in eess-ts"; `docs/python.md`, "A rule over what already breaks it": a mended finding "stays in
the file until the baseline is written again, and no run says so"; "The count is on the summary line, which the
terminal's report has"). C is by decision for stdout, and is said nowhere of the log as a whole. None is a defect. The
adopter wrote a test of its own that compares the file's count with a number in the test, and runs the rules a second
time under pytest to get a count of rules into the CI log.

## Evidence

Measured 2026-12-28 on eess-py 1.0.0 (`eess` 1.0.6, from PyPI, Python 3.13): three rules over an invented package, two
findings in a baseline.

**A.** One of the two mended, the baseline not written again:

```
✓ eess — 3 rules across 1 file · 0 failing · 1 held back by the baseline
```

Exit 0 and nothing else. The file still holds two entries. The only trace is that the number fell from 2 to 1.

**B.** The same run, `--format json`: `"summary": {"total": 0, "errors": 0, "warnings": 0, "reason": null,
"examined": null}`, and no key of the report holds what was held back.

**C.** The same run, `--format github` (what `auto` picks under `GITHUB_ACTIONS=true`): the three notes ("read 5 Python
files …", "imports resolved …", "the rule that looked at least …") and no summary line. The notes are printed in
every format; the summary line is written where the format is the terminal's and nowhere else
(`native/crates/eess-kernel-native/src/cli.rs:369`). This repository's own guide says why for stdout: summaries "print
to stderr in terminal format only, so `--format json` / `github` output on stdout stays machine-clean".

**D.** `eess baseline` twice over an unchanged project: `Baseline updated: 2 → 2 entries (+0, −0)`, and the two files
differ in the line `"generatedAt"` alone (`native/crates/eess-kernel-native/src/baseline.rs:1676`).

The survey:

- The baseline says three things of itself today, each a finding: that nothing of it matched, that a rule's words
  changed, and that a metric's measurement is one this version no longer makes (`baseline.rs`, its header). None is
  about an entry that matched nothing while others did.
- An exclusion that waives nothing is said to be unused, for `.excluding()` and, in a file the rule has a finding in,
  for a comment. So the family already tells an owner that a sanction is spent. The baseline is the one that does not.
- `eess baseline` itself says what it dropped (`(+0, −1)`), but only when it is run, and running it accepts whatever is
  new in the same stroke.
- A metric baseline that never tightens is a known gap of the same kind
  ([bug 0538](../bugs/0538-a-metric-baseline-never-tightens.md)).
- The count of what a baseline holds differs between a finding known by its file and count (`eess`) and one known by
  its subject (eess-ts): "an entry that matched nothing" has to be said for both.

## Proposed API

Shapes to argue with; none is designed.

- **A.** `eess check --baseline` says, as a note under the summary, "1 of the baseline's 2 entries matched no finding:
  write it again", and names the entries' rules and files. An option makes it fail (`--baseline-strict`, or a key in
  the file), for an owner whose rule is that the baseline only shrinks.
- **B.** `summary.heldBack` in the JSON report, and with A `summary.baselineUnmatched`.
- **C.** In the github format the summary line is a line of the log, as the notes are, on the stream they are on.
- **D.** `eess baseline` that changes no entry leaves the file as it is, byte for byte.

## Alternatives considered

- **Run `eess baseline` in CI and fail on a diff.** It tells a mended entry from nothing: a new finding moves the file
  too, and D moves it every time. With D mended it works for an owner who accepts that the check also fails on a new
  finding, which `eess check --baseline` already does.
- **Leave A to the owner's own test** (what the adopter did). It counts entries and cannot say which is spent.
- **A finding, always.** A spent entry failing every run is right for the owner above and wrong for a team that writes
  the baseline again once a week. Hence a note, and an option.

## Acceptance criteria

- **A:** with one of two accepted findings mended, the run says one entry matched nothing and names it; with the
  option, it exits 1. Break class: the count is taken of hashes and not of entries, so that a file accepted with three
  findings of one text and now holding two says nothing. The fixture has that case.
- **A, non-vacuity:** a baseline none of whose entries matched is still the existing finding ("matched 0 of its
  entries"), and not this note; a rule that could not be judged does not make its entries "unmatched" (a run that
  judged less must not tell the owner to drop what it did not look at). Break class: a rule file that failed to load
  empties the baseline by advice.
- **B:** the JSON report of a run with a baseline holds the count the terminal's line holds. Break class: the key is
  there and is 0 in a run that held findings back.
- **C:** the log of a green run in the github format holds the number of rules and of rule files, and what the baseline
  held back. Break class: stdout gains a line GitHub reads as an annotation, or a consumer of stdout breaks; the test
  reads both streams.
- **D:** two runs of `eess baseline` over an unchanged tree leave one file. Break class: the file is also left when an
  entry's line moved and nothing else did, if lines are meant to be kept current.
- Each holds for `eess-ts check --baseline` too, or the difference is decided and written.

## Open questions

- Is A a note or a finding by default? [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)
  (Proposed, not binding) would make a stale exclusion a finding; a spent baseline entry is the same kind of thing.
- Does `generatedAt` serve anyone? If it does, D is "written only when an entry changed".
- C against the decision that summaries are the terminal's: is the log of a CI run a machine's output or a reader's?
  The notes already answered that for themselves.
- Whether a rule under pytest (`.check()` takes no baseline yet, [plan 1062](../plans/1062-eess-py-after-its-first-release.md),
  group D) says the same when it does take one.

## Scope

What a run says of its baseline and of its own counts. Not: what a finding is known by
([bug 1064](../bugs/1064-a-baseline-knows-two-findings-of-one-text-in-one-element-as-one.md)), a baseline's paths
([bug 1087](../bugs/fixed/1087-a-baseline-written-outside-a-git-repository-holds-absolute-paths.md)), or the count of failing
rules ([bug 1088](../bugs/fixed/1088-the-summary-counts-a-rule-whose-findings-the-baseline-holds-back-as-failing.md)).
