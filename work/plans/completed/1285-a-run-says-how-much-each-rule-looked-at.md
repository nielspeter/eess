# Plan 1285: a run says how much each rule looked at

## Status

- **State:** Done — 2026-12-31, all six phases, in two pull requests: 1 to 4 and 6, then 5. The design is decided (2026-12-31, by the session that leads this work, under the owner's delegation) and its
  numbers stand below. What the owner may want to overrule: **each run of a command says some lines more** ("What a run says").
- **Priority:** High — a rule that looks at 4 files of 300 is green in the same words as one that looks at all of them.
- **Effort:** Medium — six phases, each reviewed in one sitting, in two pull requests: phases 1 to 4 and 6, then phase 5.
- **Created:** 2026-12-31
- **Deferred:** none. What it leaves out on purpose is under "Out of scope".
- **For:** [bug 0174](../../bugs/0174-eess-ts-reports-a-clean-gate-with-no-denominator.md), its second half. The record itself closes with the owner's text for `CLAUDE.md` (phase 6).
- **Context:** [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md) and
  [ADR-014](../../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) for the receipt;
  [plan 1248](./1248-expect-missing-names-a-glob-and-a-layer.md) for the road that `declaredMissing` takes, which this follows.

## Problem

`eess-ts check` says how many rules ran and how many failed. A rule whose glob has come to match 2 files, where it matched 200, is green
in the same words. Each receipt has the count (`examined`), and the run drops it. eess-py's runs say it; those of eess-ts, eess-md,
eess-gherkin, eess-mermaid and eess-crossvalidate do not.

Measured on this repository's own rules (43 in four rule files, over 293 modules) and on `@nielspeter/eess-ts` 1.4.0.

## What is there already

- **The count reaches the end of the run, and is dropped there.** `collect` (`native/crates/eess-kernel-native/src/cli.rs`) is
  handed each rule's receipt with `examined` in it. What a green receipt does not hold is which rule it is of, what it counts, and
  of how many there are.
- **The line and the JSON are there.** A note of the kind `looked` (`native/crates/eess-kernel-native/src/notes.rs`) makes a line
  after the summary and an entry in the document's `rules`. eess-py gives one for each rule. Handed one for each of the 43 rules at
  the end of eess-ts's run, the kernel as it was printed the line.
- **`explain`, `doctor` and `diagnose()` are not the place.** `explain` runs no rule. `doctor` and `diagnose()` read each selection
  and tell of a rule that can enforce nothing, not of one that looked at little.
- **eess-mermaid's own command** writes its summary apart (`Reporting::line`) and says no notes.

So this is no new mechanism: the dialects give the note that eess-py gives.

## What `examined` counts

| Rule                                                               | What it counts                                                                        | Of how many                             |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------- | --------------------------------------- |
| `modules`, `classes`, `functions`, `types`, `calls`, `jsxElements` | what the selection keeps, once however many conditions                                | all of the kind in the rule's project   |
| the same with `.notExist()` or `.expectEmpty()`                    | 0, and that is the pass                                                               | the same, and the one number that tells |
| `within(calls).functions()`                                        | the callbacks in the selected calls                                                   | not known without another walk          |
| `slices`, `crossLayer`, `smells.*`                                 | the slices that hold a file, the pairs, the bodies or files compared                  | none                                    |
| `correspondence()`                                                 | both sides together, 28 rows and 28 files are 56; since phase 5 each side by its name | none                                    |
| `tsconfig()`                                                       | the settings it requires (read in the code, not run)                                  | none                                    |
| a preset or `checkAll()`, in one receipt                           | the sum of its rules: `recommended()` says 25 over five files                         | none                                    |

- **One word is true for all of them: `examined`.** What was examined is said beside it, `modules` or `pairs`, and only the dialect
  knows it. "Files" would be false for most.
- **A sum is true of nothing**, for one module is counted by many rules. So `summary.examined` stays `null` for a run, and a merged
  receipt keeps an entry for each of its rules.
- **It does not say that a rule can find anything.** A ban on a folder that nothing meets looks at every module it selects: that is
  `doctor`'s. A condition that searches inside a call counts the call
  ([bug 0332](../../bugs/0332-the-callback-conditions-carry-no-callback-level-denominator.md)).

Counting all of a kind costs nothing: 9,624 calls in about 1 ms, once the project is read.

### In the other four dialects (phase 5)

Read in the engines, each held to by a test. The word is the one that the dialect's own builder has, and its findings.

| Dialect            | Rule                                                                         | What it counts                                                                                                                                                       | Of how many                                     |
| ------------------ | ---------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| eess-md            | `docs()`                                                                     | documents                                                                                                                                                            | all documents of its corpus                     |
|                    | `links()`, `pointers()`, `sections()`, `taskItems()`                         | links, pointers, sections, task items                                                                                                                                | all that the corpus holds, as the builder reads |
|                    | `rows(corpus, …)`                                                            | rows                                                                                                                                                                 | all rows of all tables in the corpus            |
|                    | `mentions(corpus, { pattern })`, `terms(corpus, …)`, `fields(corpus, …)`     | mentions, terms, fields                                                                                                                                              | all that its pattern, or its label, finds       |
|                    | `codeBlocks(await parseCodeBlocks(corpus, …))`                               | `mermaid blocks`: the language is in the word                                                                                                                        | all blocks of that language                     |
|                    | `adrEnforcement()`                                                           | documents, an entry for each of its two or three rules                                                                                                               | all documents                                   |
|                    | `honestyAtClose()`, an entry for each of its rules by the id of its findings | documents (`ledger/no-readable-state`); the open task items of closed records (`ledger/silent-open-box`); documents with a deferred one (`ledger/deferred-none-lie`) | all documents; all task items; all documents    |
| eess-gherkin       | `scenarios()`                                                                | scenarios                                                                                                                                                            | all scenarios of its feature set                |
| eess-mermaid       | `classes(diagram)`                                                           | diagram classes, for `classes` is eess-ts's word too                                                                                                                 | all classes of the diagram                      |
| the kernel         | `correspondence()`                                                           | two sides, below                                                                                                                                                     | none                                            |
| eess-crossvalidate | `adrCitationsResolve()`, `diagramMatchesCode()`                              | two sides, below                                                                                                                                                     | none                                            |
|                    | `embeddedDiagramsMatchCode()`                                                | mermaid blocks: those it reads as class diagrams                                                                                                                     | all mermaid blocks of the corpus                |
|                    | `tableErAgree()`                                                             | `erDiagram` blocks                                                                                                                                                   | none                                            |
|                    | `scenarioCitationsResolve()`                                                 | scenario citations                                                                                                                                                   | none                                            |
|                    | `scenarioTestsResolve()`                                                     | test titles: those that cite a scenario                                                                                                                              | all titles of `it('…')`                         |
|                    | `scenariosCovered()`, `scenarioExemptionsCurrent()`                          | scenarios: those it asks about                                                                                                                                       | all scenarios of the feature set                |

- **"All" is of what the head of the rule names**, before `.that()`. For `rows()` that would say nothing: its head is a selection by a
  section and a header, and a table that has lost its heading is out of the count and out of the whole. So its whole is every row of every
  table in the corpus.
- **An `it('…')` that cites no scenario is no fault**, and a convention that has slipped makes of 200 citations two. That is seen in
  "2 of 3412 test titles" and nowhere else, so its whole is said.

### A rule of two sides

"56 subjects of both sides" is 28 and 28, or 55 and 1. Both numbers are in the hands of what judges the rule, and so is what the author
calls each side, the label that the findings name it by. So the line says the two, as in this repository's `spec.rules.ts`:

```
  what each rule looked at:
    8 of 61 rows: `spec/readme-status-matches-version`
    31 of 79 links: `spec/adr-index-links-resolve`
    README package row (8) and workspace package (8): `spec/readme-packages-match-workspace`
    CLAUDE.md ADR index row (28) and ADR file (28): `spec/adr-index-matches-files`
```

- **The number of a side is how many it holds**, whichever direction is asked: `beComplete({ direction: 'left-to-right' })` counts the left
  side alone as examined, and `preserveRelations()` the left elements that have a counterpart. A right side that has fallen to one is green
  under `preserveRelations()` alone, and there the second number is the one that shows it.
- **The label stands as it is written**, in the singular as the findings use it (`ADR file "x" has no matching ADR index row`), so the
  number comes after it.
- **In `--format json`** the entry has `sides`: `[{ "label": "ADR index row", "count": 28 }, { "label": "ADR file", "count": 28 }]`, beside
  `examined`, which stays the sum it is.
- eess-ts's `crossProject()` is of two sides too, and says them in the same way.
- **In a run of more than eight such a rule is not named on the terminal**, as no rule is that has no "of how many". A side is what a
  `.select()` kept, and how many it was taken from is not in what it hands on. The JSON has both numbers.
- **A side with no label** is `left` or `right`.

To name a slice rule cost more, for its words name the slices found. They were found a second time for it: 5 ms a rule over 3,000 modules
and 31 ms with twenty globs, 41 ms of a run of 331. The entry takes the words that judging the rule made.

## What a run says

One line for each count, the smallest part first. Of a run in which the rules have eight names or fewer, each at one number, it is each
rule, and says so. Of a larger one it is at most eight names. In GitHub's log they are the same lines, and in `--format json` one of the
`notes`.

One rule:

```
  `eess/gherkin-isolated` looked at 5 of 293 modules
```

Eight rules:

```
  what each rule looked at:
    none of 293 modules: `eess/examples-md-uses-a-block`
    2 of 293 modules: `eess/md-one-link-resolver`
    5 of 293 modules: `eess/gherkin-isolated`
    11 of 293 modules: `family/re-export-complete`
    22 of 293 modules: `eess/examples-md-public-blocks-only`
    23 of 293 modules: `eess/examples-md-no-hand-built-rules`
    all 2329 functions: `eess/no-stub-comments`
    README package row (8) and workspace package (8): `spec/readme-packages-match-workspace`
```

This repository's 43, before phase 5 (four are rules of eess-md and eess-crossvalidate):

```
  the rules that looked at least, of 39 (4 other rules do not say):
    1 of 293 modules: `eess/md-one-field-verdict`, `md/rules-ledger-engine-edge-is-current`
    1 of 255 modules: `eess/examples-md-public-blocks-only` (the least of 2)
    2 of 293 modules: `eess/md-one-link-resolver`, `md/rules-import-only-the-root`
    5 of 293 modules: `eess/gherkin-isolated`
    11 of 293 modules: `family/re-export-complete`
    23 of 293 modules: `eess/md-layers-point-down`
```

The same rules once for each of seven packages, 301, where a rule set gives its rules one name in each package:

```
  the rules that looked at least, of 301:
    1 of 293 modules: `eess/md-one-field-verdict` ×7, `md/rules-ledger-engine-edge-is-current` ×7
    1 of 255 modules: `eess/examples-md-public-blocks-only` ×7 (the least of 14)
    2 of 293 modules: `eess/md-one-link-resolver` ×7, `md/rules-import-only-the-root` ×7
    5 of 293 modules: `eess/gherkin-isolated` ×7
    11 of 293 modules: `family/re-export-complete` ×7
    23 of 293 modules: `eess/md-layers-point-down` ×7
```

- **Names are counted and not rules.** Rules of one name that looked at the same number are said once, with how many (`×7`), and the eight
  are eight different names. Where rules of one name are of several projects, the line says which one it is about.
- **Where a run has more than eight**, each name stands once, where it looked at least, and `(the least of 14)` says that rules of that name
  looked at more. A rule that looked at everything is not among them, nor one that looked at nothing (it is red, or declares that it
  may), nor one with no "of how many", for whose part there is no number. The JSON has them all.
- **Where every rule looked at everything**, one line, and no names:

  ```
    every rule looked at everything: all 293 modules, all 2329 functions
  ```

  It is not nothing, for a `tsconfig.json` that has come to load 3 files in place of 293 gives just such a run, green, and the number is
  the one trace of it. Where some of more than eight looked at nothing and the others at everything, it begins `no rule looked at a part
only:`.

- **A rule that does not say it is counted**, `what each rule looked at (1 other rule does not say):`, for "each rule" and "every rule" would
  be false without it. It is one of a builder class that an adopter wrote, whose own functions would have to be called once more to know
  it, or a receipt made by hand. A receipt that merges such a rule with others hides it: the merge has no name for it.

### Why eight names, and what the lines cannot tell

Each rule that looked at 20 or more was let fall to 2, one at a time. Is it named, with its new number?

| Rules in the run                                     | One rule named | Eight rules named | Eight names, each once |
| ---------------------------------------------------- | -------------- | ----------------- | ---------------------- |
| 20                                                   | 0 of 13        | 13 of 13          | 12 of 13               |
| 43                                                   | 2 of 31        | 31 of 31          | 30 of 31               |
| 301: the 43 for each of seven packages alike         | 14 of 217      | 14 of 217         | **210 of 217**         |
| 301: the 43 for each of seven packages of other size | 8 of 133       | 10 of 133         | **122 of 133**         |
| 301 rules, each with a name of its own               | 14 of 217      | 14 of 217         | 14 of 217              |

One rule named is nearly always the same one, one that is about one file. Eight are as many as any note lists. In 301 rules eight are used up
by one or two rules of each package, and that is why names are counted.

**Why a name stands once in a large run.** Two numbers of one name are two facts, and a small run says both. In 301 rules over packages of
different sizes, all numbers of eight names are 62 entries in 36 lines, for 123 of 133. Each once is 8 entries in 6 lines, for 122.

**What they cannot tell** is the last row. With hundreds of rules of different names, many of which are about one file or two, those use up
the eight, and one that fell from 200 to 2 stands behind them. No run knows what the last one looked at. The documentation says so. The way
there is the JSON, which has every rule, compared before and after an upgrade or a change of the folders:

```bash
eess-ts check --format json | jq -r '.rules[] | "\(.examined)\t\(.ruleId // .rule)"' | sort -k2 > now.txt
diff before.txt now.txt
```

### In `--format json`

`rules` has an entry for each rule: `rule`, `ruleId`, `examined`, `of` where there is a whole, `unit`, `project` where the dialect says it
(eess-ts: its `tsconfig.json`, from the folder the command was started in, so two machines' files compare), and `declaredMissing` where the rule declares any. No flag asks for it. It is
about 250 letters a rule: 11 KB for 43 rules, 79 KB for 301. It stands after `violations`, so that a reader that cuts a long text does
not lose the findings; today it stands before them.

## How it travels

As `declaredMissing` does: in the evidence of the receipt, an entry for each rule, kept when receipts are merged, and made a note where
the run gates the receipt. eess-py keeps its own note. In the kernel's `Looked`, `of` may be missing, and `unit` is new.

**An older eess-ts says none of it, on this kernel too.** The design read in the published packages that it would, for the engine counts
and `@nielspeter/eess` ends the run. The run showed otherwise: eess-ts 1.4.0 as published, with this branch's `@nielspeter/eess` and
engine under it, writes the same to the letter as on its own kernel, in all three formats, for a green rule and a red one. It makes its
receipt of the engine's answer member by member, and leaves out what it does not know. So an adopter updates eess-ts to get the lines,
and the changeset says so.

## What the replay no longer shows, and what does

The recorded runs of eess-ts's command (about 125) and of eess-crossvalidate's (60) are the answers of the oracle, which said none of
this. They are replayed through the kernel's `Check`, which is not what ships, and `Check` leaves the count out, as it leaves out how many
findings a baseline held back. That is right only while a test of the command that ships holds the new output. These do:

| Command that ships                          | terminal                                                                                                                                                                 | json                                                     | github                                                  |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------- | ------------------------------------------------------- |
| `eess-ts check`                             | new: `packages/ts/tests/cli/what-each-rule-looked-at.test.ts`; and `watch-sees-an-edit-during-the-first-run.test.ts` beside it, which holds the whole of what a run says | the new test, the whole of `rules`, and their place      | the new test, the whole of the log                      |
| `eess-ts check` over a `correspondence()`   | new, with phase 5: `packages/crossvalidate/tests/what-a-binding-looked-at.test.ts`                                                                                       | the same                                                 | the same                                                |
| `eess check` over eess-py's rules           | `packages/py/tests/test_rests.py`, the whole of what a run rests on                                                                                                      | the same, the whole of `rules`                           | the same, the whole of the log                          |
| `eess check` over a `correspondence()`      | new, with phase 5: a case in `packages/crossvalidate/python/tests/test_correspondence.py`                                                                                | the same                                                 | the same                                                |
| `eess-mermaid check`                        | new, with phase 5: `packages/mermaid/tests/cli/what-each-rule-looked-at.test.ts`, and `github`                                                                           | the same, one report for each failing rule               |
| what the kernel writes, whoever hands it on | `native/crates/eess-kernel-native/src/notes.rs`, each text above                                                                                                         | `native/crates/eess-seam/tests/seam/py.rs`, with `rules` | `native/crates/eess-seam/tests/seam/py.rs`, and its log |

eess-py's recorded cases go through no `Check`, so nothing is taken from them.

**The 1,469 recorded rule files are run by the command that ships**, `eess-ts check … --format json`
(`native/conformance/replay/ts-rule-files.mjs`, the job `host-replays (rule-files)`), so what `Check` leaves out for a replay is in their
answers. On the first run of CI 1,285 recorded answers and 63 decided ones differed by it. `native/conformance/replay/looked.mjs` takes it
out of the native report before both kinds are compared: the note, the entries of `rules` that say how much and declare nothing missing,
and `of`, `unit` and `project` of an entry that does. It takes out nothing else, and no answer was written again: none of the records that
decided them decided this. So a `rules` that is wrong passes there. `packages/ts/tests/cli/what-each-rule-looked-at.test.ts` is where it
goes red: "in JSON, an entry for each and one note, with the findings before the entries" holds the whole of both, and the place, and "each
kind of rule says what it counts, and of how many" holds each kind in the table above.

**Phase 5 is taken out in the same way**, where a replay compares a whole receipt or a whole report of a dialect: `looked.mjs` out of what
eess-mermaid's command writes (`replay/mermaid-cli-tests.mjs`), and out of a receipt in `replay/runs.rs` and in eess-gherkin-native's
`tests/rule_support/answer.rs`, which the replays of eess-gherkin, eess-mermaid and eess-crossvalidate share. What says it is right is
`packages/crossvalidate/tests/what-a-binding-looked-at.test.ts`, which has a rule of each builder and each binding through the command that
ships, `packages/mermaid/tests/cli/what-each-rule-looked-at.test.ts` for eess-mermaid's own, and a test in each engine.

**The places that compare a whole answer**, for whoever gives a receipt a member more. Twice one was found by CI first: the rule files in the
first pull request, and in the second `test_host_calls.py`, which only the jobs with a wheel run.

| What is recorded                                                     | Whose it is           | What reads it, and where                                                                                                                                  | A new member                                                                           |
| -------------------------------------------------------------------- | --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `native/conformance/cases/ts-rule-files`                             | stock's, some decided | `replay/ts-rule-files.mjs`, the job `host-replays (rule-files)`                                                                                           | taken out by `replay/looked.mjs`                                                       |
| `native/conformance/cases/mermaid-cli-tests`                         | stock's, some decided | `replay/mermaid-cli-tests.mjs`, the job `host-replays (host)`                                                                                             | taken out by `replay/looked.mjs`                                                       |
| the rules of eess-md, eess-gherkin, eess-mermaid, eess-crossvalidate | stock's, some decided | `cargo test` of each crate, and the job `conformance` of each platform                                                                                    | taken out by `replay/runs.rs` and eess-gherkin-native's `tests/rule_support/answer.rs` |
| `native/crates/eess-seam/tests/seam/host-callback.json`              | this engine's own     | `eess-seam`'s tests; and `native/crates/eess-seam-python/tests/test_host_calls.py`, which needs a wheel: `py-tests (3.12, 3.15)` and the six `smoke` jobs | written again by `test_host_calls.py --record`                                         |
| `native/ci/smoke-expected.json`                                      | this engine's own     | `smoke.mjs`, `smoke.py` and `workers.mjs` in `native/ci`, which need the library or a wheel: the six `smoke` jobs                                         | written again by `smoke.mjs --record`                                                  |

The other recorded answers with an `examined` in them are compared by the members that they name, or hold what is printed and not a receipt.

## Phases

1. **The kernel carries it.** The entry in the evidence, kept by a merge and by a source that loaded nothing, and the note of it where a
   run gates a receipt. `of` may be missing, `unit` is new. `rules` stands after `violations`. `Check` leaves it out.
2. **The lines.** One for each count, at most eight names, and the texts above, for eess-py's runs too.
3. **`@nielspeter/eess` carries it in npm**, from the engine's answer to the end of the run, `checkAll()` and a preset's merged receipt
   included. The Python host hands the evidence on whole already; the first rules that need it there are phase 5's, and their tests hold it.
4. **eess-ts gives it** for each kind in the table; and eess-ts 1.4.0, as published, is run on this kernel in the three formats.
5. **The other dialects give it:** eess-md, eess-gherkin, eess-crossvalidate and eess-mermaid, and eess-mermaid's own command says its
   notes: after its summary, for a person; its reports in JSON are of one rule each, and hold that rule's entry. Their builders are the
   kernel's own, and four places on that road read an evidence member by member and dropped this one: `collectViolations()`'s, the
   terminal's (`evidenced`), the kernel's answer of a judged rule (`receipt_answer`), and what `violations()` answers. From here on "each
   rule" is true of a run of any of them.
6. **The guide:** `docs/cli.md` and eess-py's README, with what the lines cannot tell at 300 rules, the `jq` and `diff` lines, and that
   under a test runner `.violations().examined` is the number to assert on. The text of the instruction in `CLAUDE.md` that
   [bug 0174](../../bugs/0174-eess-ts-reports-a-clean-gate-with-no-denominator.md) began with is handed to the owner, whose file it is.

Phase 5 came after phase 6 in the order of the pull requests, so the guide said "each rule of eess-ts and eess-py" between them.

**Built** (2026-12-31): all six.

## Test inventory

- the texts above, of the kernel, to the letter; two rules with one id; a rule with no id; a run of two projects;
- an entry of each kind of rule in the table, with what it counts and of how many, through the command that ships;
- a rule that falls from many to two is named, in a run of 20;
- a merged receipt keeps an entry for each of its rules, and `summary.examined` stays `null`;
- the document's keys in their order, `violations` before `rules`;
- a sabotage row for each: the entry dropped by a merge, by the host, by the gate; the order turned round; the ninth name; a rule that does
  not say it, not counted;
- eess-ts 1.4.0 as published, on this kernel, in the three formats: run by hand, for it needs the published package;
- a rule of each builder of the other four dialects and of each binding, and each side of a rule that compares two, through the command
  that ships; the same in Python for `correspondence()`, `docs()` and `links()`; and eess-mermaid's own command in its three formats.

## Out of scope

- **A rule that shrank since the last run.** One run cannot know it. It needs a number to hold the run to: one kept from an earlier run
  ([plan 0073](../0073-violation-telemetry-rule-staleness.md) is about keeping runs), or one that the author writes in the rule.
- **A flag that lists every rule on the terminal.** The JSON has them.
- **What a green `.check()` in a test says.** It says nothing, and stays so. Most rules that could be counted, by the text of rule files
  in other projects, are run so: about ten projects, beside about five that hand their rules to the command.
- A reporter for a test runner.
