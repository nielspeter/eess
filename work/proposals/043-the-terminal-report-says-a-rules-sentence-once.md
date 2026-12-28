# Proposal 043 — the terminal report says a rule's sentence once

**State:** Draft — filed 2026-12-28, not reviewed. Surveyed in the kernel's report; measured on eess-py 1.0.0 on a generated project; no design spiked.
**Priority:** Low — no verdict moves and nothing is hidden. A rule over many places has a long sentence, and the terminal's report prints it whole with every finding, so the findings are hard to find between the copies.
**Origin:** inbound · the trial of eess-py 1.0.0 on the first Python adopter, 2026-12-28 (a rule whose glob names 19 members has a sentence of about 900 characters, printed 20 times in a first run: its figures); measured here on a generated project, and read in the kernel, where it is the family's.
**Affects:** the kernel's terminal report (`native/crates/eess-kernel-native/src/format.rs`), so every dialect's command and both hosts.

## Problem

A rule's sentence is made from its steps: every glob, every name. "One glob with braces" is how the guide says several
places are written, and a rule that forbids eight modules in twenty folders has a sentence of 300 characters. The
terminal's report heads each finding with `Rule: <id> — <sentence>`. With an id the reader knows the rule from its
first word, and reads the same paragraph again for each finding.

## Evidence

Measured 2026-12-28 on eess-py 1.0.0 (`eess` 1.0.6, from PyPI, Python 3.13): one rule with an id, over 20 generated
folders by one brace glob, forbidding eight modules; each folder breaks it twice.

- 40 findings; the report is 27,016 bytes; the 40 `Rule:` lines are 13,120 of them, each 328 characters and the same.
- `--format github` does not repeat it: each annotation's title is the rule's id, and its message says what was found
  ("modules named 'sqlite3', one of 8"), 11,983 bytes in all. `--format json` holds the sentence in each finding's
  `rule`, which is what a program wants.

The survey: the line is written for each finding by the kernel's one formatter (`single`,
`native/crates/eess-kernel-native/src/format.rs:60`), for every dialect; it is the format eess-ts has had since before
the family. The formatter already keeps what it last printed (its `last`, for a finding's file) to leave a repeat out.
A rule with no id has only its sentence to be known by.

## Proposed API

No new word for an author. In the terminal's report, a rule that has an id is named by its id on each finding, and its
sentence is printed once: with the first finding of the rule, or in a heading over the rule's findings. A rule without
an id is printed as today.

## Alternatives considered

- **Cut the sentence** at a length. It hides the part that differs between two long rules.
- **Group the findings by rule** under one heading. A larger change to the report's order, which is by rule already.
- **Leave it,** and advise an id and `--format github`. The terminal is where a first run is read.

## Acceptance criteria

- A run of one rule with an id and 40 findings prints the rule's sentence once. Break class: the sentence is left out
  of a finding of another rule that follows (two rules whose findings alternate in the report, or two rule files with
  rules of one id); the fixture holds two rules.
- A rule with no id keeps its sentence on every finding.
- `--format json` and `--format github` do not move by a byte.
- eess-ts's recorded terminal reports are a decided answer where they move, named with this record.

## Open questions

- Whether the stock format, which the recorded cases hold, may move at all, or only for hosts and dialects after
  eess-ts.
- Once per rule, or once per rule file.

## Scope

How often the terminal's report prints a rule's sentence. Not: where a rule's own finding is placed
([proposal 039](./039-a-finding-of-a-rule-itself-is-placed-at-the-rules-line.md)), nor how the sentence is made.
