# Plan 1063: a baseline for rules written in Python

## Status

- **State:** Done — built 2026-12-27 in two pull requests into `eess-py`, the kernel's half and then the
  command line's, and closed with the second. Before that: Ready, by the owner's decisions of
  2026-12-27: eess-py's first release waits for this; the command line only; a finding known by its
  file too, and counted.
- **Priority:** High — eess-py's first release is held for it.
- **Effort:** Small — two pull requests of about a day each.
- **Created:** 2026-12-27
- **Context:** task 45 of [plan 1062](../1062-eess-py-after-its-first-release.md) (group D), whose row
  says "baselines, as the kernel keeps them", and which waited for that plan's task 99. This plan builds
  the part of it that needs nothing of task 99.

## Problem

A Python project cannot adopt a rule its code already breaks. `have_a_reason()` finds 616 comments
of 635 in the five projects the row was written from; an author who turns it on has a red build and
no way to say "these, and no more". eess-ts has had that since its first release: `eess-ts baseline`
writes what the rules find now, and `eess-ts check --baseline` fails only on what is new. Python's
`eess check` knows `--format` and nothing else.

The family's baseline cannot be taken as it is. It knows a finding by its rule and its text
(`hash_violation`: the rule's description, the element, the message), with no file and no line.
eess-ts names an element by what it is (`OrderService.total`). eess-py names it by its text: every
bare `# type: ignore` of a project is the element `# type: ignore` with the one message, and every
call of `os.getenv` likewise. Measured on a wheel of the first build (998fd419): a project with three
such comments, baselined; a fourth in a new file; `eess check --baseline` answered `0 failing`. On
one project of the wide comparison, `have_a_reason()` gives 488 findings in 62 identities. A baseline
that lets a new violation through is not one.

## Decisions

- **The command line, in eess-ts's words:** `eess baseline <rules.py>… --output <file>` (the file is
  `arch-baseline.json` where none is named) and `eess check --baseline <file> <rules.py>…`. One
  command for the rules of every dialect. `.check()` takes no baseline: that is task 99 of
  [plan 1062](../1062-eess-py-after-its-first-release.md), and the page says so.
- **No second mechanism.** The run's end is the kernel's, as it was: the `eess` run reads the file its
  `filters` name, as the kernel's own `Check::begin` does, and the file is written by the kernel's
  `baseline` command with the tool's name a parameter. eess-ts's command hands its baseline as a
  function the run calls back; Python's reporting handle is asked with data only, so the path is read
  in the engine.
- **Known by the file too, and counted** (`"identity": "file-and-count"`, the `eess` run's only): a
  finding's hash holds its file from the identity root, and it is known as many times as the file
  holds it, which the file already says, for it has an entry for each finding. One more in a file is
  new: which of findings that say the same is the new one cannot be told, so that file's are
  reported, with the count that grew, and no other file's.
- **Each reader refuses the other's file, by name.** `eess check` says of a file with no such
  `identity` that it was not written by `eess baseline`, and reads none of it; the kernel's own
  `check` says the same of a file that has it. eess-ts's `withBaseline()` throws for one, naming what
  to write, before a rule runs: the `Baseline` it answers is built in TypeScript and holds no place
  for the marker, so a finding could not be carried; a throw that names the file fails the run as
  loudly. eess-ts's own files and recorded answers do not move.
- **The summary says how many findings the baseline held back**, for the `eess` run only. The
  family's line says none; eess-ts's is stock's and stays.
- **Python's words:** what a baseline says of itself tells a Python author `eess baseline …`, with no
  `npx`, no function of TypeScript's and no release of eess-ts's.

## Piece 1 — the kernel and the seam

`dialect::Identity` and its hashes; `Baseline::known_by_file()`, the count, the finding of a count
that grew and the finding of another identity's file; `generate_baseline_as` and its marker;
`Baseline::said_in()` and Python's words; the held-back count on `Summary`; the `eess` run's read of
`filters.baseline`; the run `eess-baseline`; eess-ts's refusal in its `withBaseline` call.

## Piece 2 — the command line, its proof and the page

`--baseline` and `baseline` in `packages/core/python/src/eess/_cli.py`; the tests through
`python -m eess`; `docs/python.md`'s "A rule over what already breaks it", run by
`native/ci/docs_python.py`; the proof on a project of the wide comparison.

## Files changed

| piece | files                                                                                                                                                                       |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1     | `native/crates/eess-kernel-native/src/baseline.rs`, `cli.rs`; `native/crates/eess-seam/src/kernel/run.rs`, `tests/seam/py.rs`; `native/crates/eess-ts-native/src/called.rs` |
| 2     | `packages/core/python/src/eess/_cli.py`; `packages/py/tests/test_baseline.py` (new); `docs/python.md`; `native/ci/docs_python.py`; `scripts/api/python-layout.mjs`          |

## Test inventory

| piece | test                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| ----- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1     | the kernel's `a_counted_baseline_knows_a_finding_by_its_file_as_often_as_it_holds_it`, `a_baseline_of_python_rules_says_what_a_python_author_runs` and `a_summary_says_how_many_findings_the_baseline_held_back`; the seam's `a_python_run_writes_a_baseline_and_fails_only_on_what_is_new`; the recorded pool of eess-ts's baseline findings and the kernel's recorded cases, unchanged; each deciding branch broken in place once, and red |
| 2     | `packages/py/tests/test_baseline.py`, through `python -m eess`: red on the wheel of 998fd419 where a new finding of a known text must fail, green after; the page's commands                                                                                                                                                                                                                                                                 |

## Limits

- **One mended and one added, of the same text in the same file, passes.** The count is the one the
  baseline holds. Pinned by a test, and said on the page.
- **A moved or renamed file is new findings where it is now.** The run fails on them; the entries of
  where it was match nothing, and the next `eess baseline` says so in its delta. Where nothing of a
  baseline matches, the run says so and names moved files among the causes.
- **A mended finding is not said by `check`**, in this host as in eess-ts: it is the `−` of the next
  `baseline` run. Left as the family has it.
- **The count is on the summary line**, which only the terminal's report has.

## Out of scope

- `.check(baseline=…)`, `.warn()`, `.violations()` and pytest: task 99 of
  [plan 1062](../1062-eess-py-after-its-first-release.md).
- `diffAware()` and `--changed`, a `root` option, and a configuration file that names the baseline:
  the rest of task 45 there.
- The same coarseness in eess-ts within one element, read and not measured:
  [bug 1064](../../bugs/1064-a-baseline-knows-two-findings-of-one-text-in-one-element-as-one.md).

## Progress

- [x] Piece 1 — the kernel and the seam
- [x] Piece 2 — the command line, its proof and the page. On pydantic's own package, of the wide
      comparison: 312 findings of `have_a_reason()` behind a baseline, `0 failing · 312 held back`; one
      more bare `# type: ignore` in a new file fails with that one alone; one more in a file that holds
      one fails with that file's two and "accepted 1 … finds 2".
