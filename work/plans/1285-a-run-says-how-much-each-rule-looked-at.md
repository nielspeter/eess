# Plan 1285: a run says how much each rule looked at

## Status

- **State:** Ready — the design is decided (2026-12-31, by the session that leads this work, under the owner's delegation) and its
  numbers stand below. What the owner may want to overrule: **each run of a command says some lines more** ("What a run says").
- **Priority:** High — a rule that looks at 4 files of 300 is green in the same words as one that looks at all of them.
- **Effort:** Medium — six phases, each reviewed in one sitting, in two pull requests: phases 1 to 4 and 6, then phase 5.
- **Created:** 2026-12-31
- **Closes:** [bug 0174](../bugs/0174-eess-ts-reports-a-clean-gate-with-no-denominator.md), its second half.
- **Context:** [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) and
  [ADR-014](../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) for the receipt;
  [plan 1248](./completed/1248-expect-missing-names-a-glob-and-a-layer.md) for the road that `declaredMissing` takes, which this follows.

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

| Rule                                                               | What it counts                                                       | Of how many                             |
| ------------------------------------------------------------------ | -------------------------------------------------------------------- | --------------------------------------- |
| `modules`, `classes`, `functions`, `types`, `calls`, `jsxElements` | what the selection keeps, once however many conditions               | all of the kind in the rule's project   |
| the same with `.notExist()` or `.expectEmpty()`                    | 0, and that is the pass                                              | the same, and the one number that tells |
| `within(calls).functions()`                                        | the callbacks in the selected calls                                  | not known without another walk          |
| `slices`, `crossLayer`, `smells.*`                                 | the slices that hold a file, the pairs, the bodies or files compared | none                                    |
| `correspondence()`                                                 | both sides together: 28 rows and 28 files are 56                     | none                                    |
| `tsconfig()`                                                       | the settings it requires (read in the code, not run)                 | none                                    |
| a preset or `checkAll()`, in one receipt                           | the sum of its rules: `recommended()` says 25 over five files        | none                                    |

- **One word is true for all of them: `examined`.** What was examined is said beside it, `modules` or `pairs`, and only the dialect
  knows it. "Files" would be false for most.
- **A sum is true of nothing**, for one module is counted by many rules. So `summary.examined` stays `null` for a run, and a merged
  receipt keeps an entry for each of its rules.
- **It does not say that a rule can find anything.** A ban on a folder that nothing meets looks at every module it selects: that is
  `doctor`'s. A condition that searches inside a call counts the call
  ([bug 0332](../bugs/0332-the-callback-conditions-carry-no-callback-level-denominator.md)).

Counting all of a kind costs nothing: 9,624 calls in about 1 ms, once the project is read.

## What a run says

One line for each count, the smallest part first, and at most eight rules named. Of a run of eight rules or fewer it is each rule, and
says so. In GitHub's log they are the same lines, and in `--format json` one of the `notes`.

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
    16 pairs: `spec/readme-packages-match-workspace`
```

This repository's 43 (the design took each rule's whole from one project; two of them are over another, `examples/`):

```
  the rules that looked at least, 8 of 43:
    1 of 293 modules: `eess/examples-md-public-blocks-only`, `eess/md-one-field-verdict`, `md/rules-ledger-engine-edge-is-current`
    2 of 293 modules: `eess/md-one-link-resolver`, `md/rules-import-only-the-root`
    5 of 293 modules: `eess/gherkin-isolated`
    11 of 293 modules: `family/re-export-complete`
    22 of 293 modules: `eess/examples-md-public-blocks-only`
```

The same rules once for each of seven packages, 301:

```
  the rules that looked at least, 8 of 301:
    1 of 293 modules: `pkg-1/examples-md-public-blocks-only`, `pkg-1/md-one-field-verdict`, `pkg-1/rules-ledger-engine-edge-is-current`, `pkg-2/examples-md-public-blocks-only`, `pkg-2/md-one-field-verdict`, `pkg-2/rules-ledger-engine-edge-is-current`, `pkg-3/examples-md-public-blocks-only`, `pkg-3/md-one-field-verdict`, and 13 more
```

- **Where a run has more than eight**, a rule that looked at everything is not among them, nor one that looked at nothing (it is red,
  or declares that it may), nor one with no "of how many", for whose part there is no number. The JSON has them all.
- **Where every rule looked at everything**, one line, and no names:

  ```
    every rule looked at everything: all 293 modules, all 2329 functions
  ```

  It is not nothing, for a `tsconfig.json` that has come to load 3 files in place of 293 gives just such a run, green, and the number is
  the one trace of it.

### Why eight, and what the line cannot tell

Each rule that looked at 20 or more was let fall to 2, one at a time. Is it named?

| Rules in the run          | One rule named | Eight named |
| ------------------------- | -------------- | ----------- |
| 20                        | 0 of 13        | 13 of 13    |
| 43                        | 2 of 33        | 33 of 33    |
| 301 (the 43, seven times) | 14 of 231      | 14 of 231   |

One name is nearly always the same rule, one that is about one file. Eight are as many as any note lists.

**At 300 rules the lines cannot tell it, and the documentation says so.** The way there is the JSON, which has every rule, compared
before and after an upgrade or a change of the folders:

```bash
eess-ts check --format json | jq -r '.rules[] | "\(.examined)\t\(.ruleId // .rule)"' | sort -k2 > now.txt
diff before.txt now.txt
```

### In `--format json`

`rules` has an entry for each rule: `rule`, `ruleId`, `examined`, `of` where there is a whole, and `unit`. No flag asks for it. It is
about 250 letters a rule: 11 KB for 43 rules, 79 KB for 301. It stands after `violations`, so that a reader that cuts a long text does
not lose the findings; today it stands before them.

## How it travels

As `declaredMissing` does: in the evidence of the receipt, an entry for each rule, kept when receipts are merged, and made a note where
the run gates the receipt. eess-py keeps its own note. In the kernel's `Looked`, `of` may be missing, and `unit` is new.

**An older eess-ts on this kernel says it too.** eess-ts 1.4.0 takes `@nielspeter/eess` `^1.3.0`, which pins its engine exactly; the
engine counts, `@nielspeter/eess` carries the receipt and ends the run, and eess-ts has no part in it. The exit code is the same, and the
JSON gets keys and loses none. That was read in the published packages, and phase 4 runs it.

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
| what the kernel writes, whoever hands it on | `native/crates/eess-kernel-native/src/notes.rs`, each text above                                                                                                         | `native/crates/eess-seam/tests/seam/py.rs`, with `rules` | `native/crates/eess-seam/tests/seam/py.rs`, and its log |

eess-py's recorded cases go through no `Check`, so nothing is taken from them.

## Phases

1. **The kernel carries it.** The entry in the evidence, kept by a merge and by a source that loaded nothing, and the note of it where a
   run gates a receipt. `of` may be missing, `unit` is new. `rules` stands after `violations`. `Check` leaves it out.
2. **The lines.** One for each count, at most eight names, and the texts above, for eess-py's runs too.
3. **`@nielspeter/eess` carries it in npm**, from the engine's answer to the end of the run, `checkAll()` and a preset's merged receipt
   included. The Python host hands the evidence on whole already, and a test says so.
4. **eess-ts gives it** for each kind in the table; and eess-ts 1.4.0, as published, is run on this kernel in the three formats.
5. **The other dialects give it:** eess-md, eess-gherkin, eess-crossvalidate and eess-mermaid, and eess-mermaid's own command says its
   notes. From here on "each rule" is true of a run of any of them.
6. **The guide:** `docs/cli.md` and eess-py's README, with what the lines cannot tell at 300 rules, the `jq` and `diff` lines, and that
   under a test runner `.violations().examined` is the number to assert on. The text of the instruction in `CLAUDE.md` that
   [bug 0174](../bugs/0174-eess-ts-reports-a-clean-gate-with-no-denominator.md) began with is handed to the owner, whose file it is.

Phase 5 comes after phase 6 in the order of the pull requests, so the guide says "each rule of eess-ts and eess-py" until then.

## Test inventory

- the texts above, of the kernel, to the letter; two rules with one id; a rule with no id; a run of two projects;
- an entry of each kind of rule in the table, with what it counts and of how many, through the command that ships;
- a rule that falls from many to two is named, in a run of 20;
- a merged receipt keeps an entry for each of its rules, and `summary.examined` stays `null`;
- the document's keys in their order, `violations` before `rules`;
- a sabotage row for each: the entry dropped by a merge, by the host, by the gate; the order turned round; the ninth name.

## Out of scope

- **A rule that shrank since the last run.** One run cannot know it. It needs a number to hold the run to: one kept from an earlier run
  ([plan 0073](./0073-violation-telemetry-rule-staleness.md) is about keeping runs), or one that the author writes in the rule.
- **A flag that lists every rule on the terminal.** The JSON has them.
- **What a green `.check()` in a test says.** It says nothing, and stays so. Most rules that could be counted, by the text of rule files
  in other projects, are run so: about ten projects, beside about five that hand their rules to the command.
- A reporter for a test runner.
