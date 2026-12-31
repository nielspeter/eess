# Bug 0174: eess-ts reports a clean gate with no denominator

## Status

- **State:** Draft — reproduced and measured; the first half is fixed, and the second has a design (Design, below) that
  waits for a decision.
- **Found:** 2026-08-20, enforcement review of the `fold-audit-0154-0160` branch
  (finding M4). The reviewer's stated cause was wrong — it concluded no emitter
  existed anywhere — which is why this record leads with the measurement.
- **Severity:** the repo's central instruction about vacuity points at a line
  that two of the three gates it names never print.

## Symptom

`CLAUDE.md` tells every agent working in this repo:

> `check:arch` / `check:spec` → `✓ eess-ts — N rules across M files · 0 failing
(Xs)`; `check:diagram` → the same for `eess-mermaid`.
>
> If a count reads zero or far lower than expected, the gate matched nothing —
> treat that as a red flag (a vacuous rule or wrong glob), not a pass.

Measured at `4a0e26c`, a clean `npm run check:arch`:

```
stdout: 0 bytes
stderr: only the `[eess] 21 findings suppressed by inline // eess-exclude` notice
exit:   0
```

No summary. Same for `check:spec` and `check:family`. `check:diagram` does print
one, because the emitter exists in exactly one place —
`packages/mermaid/src/cli/commands/check.ts:41` — and was never ported to
`eess-ts`'s CLI.

So the two gates that carry this repo's architecture and spec enforcement
announce "zero findings" as a **bare exit code**, and the documented way to tell a
real green from a vacuous one is unavailable precisely where it matters most.

## Repro

```bash
npm run check:arch 2>/dev/null   # stdout is empty
npm run check:arch 2>&1 >/dev/null | grep '✓'   # no match
npm run check:diagram 2>&1 >/dev/null | grep '✓'
# ✓ eess-mermaid — 1 rule across 1 file · 0 failing (246ms)
```

## Root cause

At the native cutover the summary line and JSON summary are the kernel's
(`crates/eess-kernel-native/src/cli.rs` `Summary::line`, about line 386, and the JSON summary about
line 484); stock's `packages/ts/src/cli/commands/check.ts` lines 215-216 and
`packages/mermaid/src/cli/commands/check.ts` lines 39-52 are gone. The denominator, once its design
is picked, goes there.

`packages/ts/src/cli/commands/check.ts`'s `runCheck` returns the error count
directly after `writeReport` and the two footnote notices. There is no summary
branch. `packages/mermaid/src/cli/commands/check.ts:39-52` has one, added with
the sibling dialect and never mirrored.

### Corrected 2026-08-21 — "never mirrored" was wrong; it was a REGRESSION

**This diagnosis was false, and the falseness was load-bearing.** `eess-ts` had
the emitter. It is on `main` at `packages/ts/src/cli/commands/check.ts` lines 215-216 at 8595143
and it ships in published `eess-ts@0.2.1` (`git show v0.2.1:packages/ts/src/cli/commands/check.ts`).

**The commit that removed it cannot be cited by sha.** It was the wholesale
replacement of `eess-ts`'s src and tests with ts-archunit's, on the
`adopt-ts-archunit-tests` branch — and PR #72 landed **squashed** as `7031427`, so
that branch's individual commits are ancestors of neither `main` nor this branch
and die when it is pruned. Reproduce against the squash instead:
`git show 7031427 -- packages/ts/src/cli/commands/check.ts`.

So the summary line was not a port that never happened — it was a **regression
this branch introduced**, and filing it as a never-had-it gap is why no changeset
declared it and why nobody went looking for what else that commit dropped. A
wrong fault attribution sends the next reader in circles, which is the failure
this very record is about.

Found by an adopter review that installed the packed tarball and compared it
against `0.2.1` — the only method that could have distinguished the two.

**The first half is fixed** (restored, and the symbol now derives from the same
error count as the exit code). `CLAUDE.md` carried the same wrong diagnosis and
is corrected with it. **The second half below stands unchanged and is why this
record stays open.**

## The part that is NOT just a missing port

Porting the mermaid line verbatim would make `CLAUDE.md`'s _sentence_ true and its
_instruction_ still false. Mermaid's denominator is `builders.length` rule objects
across `args.ruleFiles.length` files — neither number moves when a glob goes dead.
A rule whose selector matches nothing still counts as one rule. So:

> "If a count reads zero or far lower than expected, the gate matched nothing"

cannot be acted on with a rule count. The number that answers vacuity is
`examined` — the [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) evidence quantity the floor already reads. It is not
reachable from the CLI today: `RuleBuilderLike` (`packages/core/src/rule-builder-like.ts:9`)
declares only `violations()`, deliberately, so presets can satisfy it without
depending on CLI types.

That makes this a design question, not a copy-paste, and it is why the fix is not
built here:

- widen `RuleBuilderLike` with an optional `examinedUnits?: () => number` (the
  duck-typed shape `core/diagnose.ts:48` already uses), or
- have the CLI count source files in the loaded project, which is honest about
  corpus size but says nothing about what any rule selected, or
- decide the rule/file count is the intended signal and correct `CLAUDE.md`'s
  instruction to match what it can actually detect.

Whichever is chosen applies to `eess-mermaid` too — its existing line has the
same blind spot.

**Added 2026-10-18: eess-md inherits it.** [Plan 0457](../plans/completed/0457-a-rule-limited-to-the-documents-the-caller-chooses.md)'s
`inDocuments` scope reports its counts (documents matched, elements examined) only when a rule
examined zero, inside the finding. On a green run no CLI prints them, which is this bug's open half.
The plan narrows [proposal 017](../proposals/017-md-blocks-to-check-a-documents-shape.md)'s "reports both counts" to the zero path and leaves the green-path
counts here, together with consumer-feedback decision 3's count of frozen documents a selection
excluded, which no plan computes yet.

**Added 2026-12-23: eess-py says it.** Since [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
task 42 a run of eess-py ends with the rule that looked at the smallest part of what it is about, with the count of what it
examined, how many there are and in how many of the files read ("the rule that looked at least: `one-config`, 10 of the 489
Python files read"), and `--format json` gives each rule's id, what it examined and of how many (`rules`). The dialect tells the
kernel in a note of the rule (`looked`, `eess-kernel-native`'s `notes.rs`), and the kernel says it for any dialect that gives
one. eess-ts and the other dialects give none, so their output is what it was, and this bug stays open for them.

**Added 2026-12-28: a Python host over eess-md, and where the number is.** A second Python adopter ran eess-md 1.0.6 through
`eess check` over 91 documents and could not tell from the run whether a green would have looked at its links (about 151,
by its own count) and pointers. Measured here on the released packages (`eess` 1.0.6, `eess-md` 1.0.6, from PyPI), two rules
over an invented corpus: the terminal says `✓ eess — 2 rules across 1 file · 0 failing` and no line more, and
`--format json` holds `summary`, `untestedAllowlists`, `commentSuppressed` and `violations`, with
`"examined": null` in the summary and no `rules` and no `notes`. The number is made and not said: the same rule's
`.violations().examined` answers 4, the links it judged. So each rule's receipt holds it, and the command, which ends
the rules of a run together, writes a summary that has no place for one rule's count; the count reaches a report only
through the note a dialect gives of its rule (`looked`), which eess-py gives and eess-md does not. For eess-py the
summary's `examined` is `null` too, and the counts are in `rules`.

**Evidence of the open half, 2026-12-29:** the changeset of
[bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md) had to hand
adopters a script to learn which files a rule judged before and after an upgrade: no command says it. `eess-ts check
--format json` (1.0.7) has a field for the count, `summary.examined`, and writes `null` in it on a green run.

**Added 2026-12-30: the two dialects side by side, as released.** Two rules of the same kind over a small project of each language.
`@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm) says `✓ eess-ts — 5 rules across 1 file`, where the file is the rule file, and `--format json` holds
`"examined": null` with no `rules` and no `notes`. eess-py 1.1.2 (`eess` 1.2.0, from PyPI) says how many Python files it read, against which packages, and
which rule looked at least, and its JSON has `examined` and `of` for each rule. What it costs: a rule of a TypeScript project looked at 4 of the
49 methods it was written for, for months, and the run had no line that could show it; the one trace was a notice of an exclusion that excluded nothing.

## Fix

Not built. `CLAUDE.md` has been corrected in the meantime to describe what the
gates actually print, so nothing false ships while this is open.

## Design (2026-12-31, for a decision)

What a run says of how much each rule looked at. Measured on this repository's own rules (43 in four rule files, over 293 modules)
and on `@nielspeter/eess-ts` 1.4.0. No engine code is written.

### What is there already

- **The count reaches the end of the run, and is dropped there.** `collect` (`native/crates/eess-kernel-native/src/cli.rs`) is
  handed each rule's receipt with `examined` in it. What a green receipt does not hold is which rule it is of, what it counts, and
  of how many there are.
- **The line and the JSON are there.** A note of the kind `looked` (`native/crates/eess-kernel-native/src/notes.rs`) makes a line
  after the summary, "the rule that looked at least: …", and an entry in the document's `rules`. eess-py gives one for each rule.
  The end of eess-ts's run reads such notes too. Handed one for each of the 43 rules, the kernel as it is printed the line. Only
  eess-ts, eess-md, eess-mermaid, eess-gherkin and eess-crossvalidate give none.
- **`explain`, `doctor` and `diagnose()` are not the place.** `explain` runs no rule. `doctor` and `diagnose()` read each selection
  and tell of a rule that can enforce nothing, not of one that looked at little. Under a test runner a rule already answers `.violations().examined`.
- **eess-mermaid's own command** writes its summary apart (`Reporting::line`) and says no notes.

So this is no new mechanism: the dialects give the note that eess-py gives.

### What `examined` counts

| Rule                                                               | What it counts                                                       | Of how many                             |
| ------------------------------------------------------------------ | -------------------------------------------------------------------- | --------------------------------------- |
| `modules`, `classes`, `functions`, `types`, `calls`, `jsxElements` | what the selection keeps, once however many conditions               | all of the kind in the project          |
| the same with `.notExist()` or `.expectEmpty()`                    | 0, and that is the pass                                              | the same, and the one number that tells |
| `within(calls).functions()`                                        | the callbacks in the selected calls                                  | not known without another walk          |
| `slices`, `crossLayer`, `smells.*`                                 | the slices that hold a file, the pairs, the bodies or files compared | none                                    |
| `correspondence()`                                                 | both sides together: 28 rows and 28 files are 56                     | none                                    |
| `tsconfig()`                                                       | the settings it requires (read in the code, not run)                 | none                                    |
| a preset or `checkAll()`, in one receipt                           | the sum of its rules: `recommended()` says 25 over five files        | none                                    |

- **One word is true for all of them: `examined`.** What was examined has to be said beside it, `modules` or `pairs`, and only the
  dialect knows it. "Files" would be false for most.
- **A sum is true of nothing**, for one module is counted by many rules. So `summary.examined` stays `null` for a run, and a merged
  receipt keeps an entry for each of its rules.
- **It does not say that a rule can find anything.** A ban on a folder that nothing meets looks at every module it selects: that is
  `doctor`'s. A condition that searches inside a call counts the call ([bug 0332](./0332-the-callback-conditions-carry-no-callback-level-denominator.md)).

Counting all of a kind costs nothing: 9,624 calls in about 1 ms, once the project is read.

### What a run would print

| Format   | Today, green                    | With this                                                             |
| -------- | ------------------------------- | --------------------------------------------------------------------- |
| terminal | the summary                     | one line more, on stderr                                              |
| `github` | nothing                         | the same line in the log, on stdout, as eess-py's                     |
| `json`   | `"examined": null`, and no rule | `rules`: each rule with `rule`, `ruleId`, `examined`, `of` and `unit` |

The line names one rule today. For a run of one rule that is right. For 20 rules or more it is nearly always the same rule, one that
is about one file: here `eess/examples-md-public-blocks-only`, 1 of the 293 modules, whatever becomes of the others. I let each rule
that looked at 20 or more fall to 2, one at a time, and asked whether the line names it:

| Rules in the run          | The one that looked at least | The eight that looked at least |
| ------------------------- | ---------------------------- | ------------------------------ |
| 20                        | 0 of 13                      | 13 of 13                       |
| 43                        | 2 of 33                      | 33 of 33                       |
| 301 (the 43, seven times) | 14 of 231                    | 14 of 231                      |

So the line should name eight, those with the same count together. Eight is as many as any note lists. This repository's would be:

```
✓ eess-ts — 43 rules across 4 files · 0 failing (…)
  the rules that looked at least: 1 of the 293 modules (`eess/examples-md-public-blocks-only`, `eess/md-one-field-verdict`, `md/rules-ledger-engine-edge-is-current`); 2 of the 293 modules (`eess/md-one-link-resolver`, `md/rules-import-only-the-root`); 5 of the 293 modules (`eess/gherkin-isolated`); 11 of the 293 modules (`family/re-export-complete`); 22 of the 293 modules (`eess/examples-md-public-blocks-only`)
```

A rule with no "of how many" is in the JSON and not in the line. (Two of these rules are over another project, `examples/`; the
design takes each rule's own project.)

**At 300 rules no line can tell it.** The JSON can, for it has every rule. It grows by about 250 letters a rule: 11 KB for the 43
rules, 79 KB for 301. `rules` stands before `violations` in the document today, so a reader that cuts a long text loses the
findings. It should come last.

### A rule that shrank since the last run is another feature

One run cannot know it. It needs a number to hold the run to: one kept from an earlier run, or one that the author writes in the
rule. Neither is designed here; [plan 0073](../plans/0073-violation-telemetry-rule-staleness.md) is about keeping runs. With `rules` in the JSON two runs can be compared by hand, before and after an
upgrade or a change of the folders. That is what [bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md)'s
changeset had to hand adopters a script for:

```bash
eess-ts check --format json | jq -r '.rules[] | "\(.examined)\t\(.ruleId // .rule)"' | sort -k2 > now.txt
diff before.txt now.txt
```

### An older eess-ts on the new kernel

It would print the new line too. eess-ts 1.4.0 takes `@nielspeter/eess` `^1.3.0`, which pins its engine exactly. The engine counts,
and `@nielspeter/eess` carries the receipt and ends the run; eess-ts itself has no part in it. That is read in the published
packages and not run. What it prints would be true, the exit code is the same, and the JSON gets keys and loses none.

### How it travels

As `declaredMissing` does ([plan 1248](../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md)): in the evidence of the receipt, an entry for each rule, kept when receipts are merged,
and made a note where the run gates the receipt. eess-py keeps its own note. Two changes to the kernel's `Looked`: `of` may be
missing, and `unit` is new.

### What pins the output of today

- **The recorded runs of eess-ts's command**, about 125 (some 62 on the terminal, 34 in JSON and 30 for GitHub), and 60 more of eess-crossvalidate's.
  They are replayed through the kernel's `Check` and not through the command that ships. The field `says_held_back` has the same
  split already: `eess check` says how many findings a baseline held back, and the replay does not. With one more field of that kind
  no recorded run changes, but for up to three in `native/conformance/cases/host/eess-ts.json`. Without it each of them is a decided answer.
- **`packages/ts/tests/cli/watch-sees-an-edit-during-the-first-run.test.ts`** holds the whole of what a run writes. The other tests
  of the command ask for the summary alone (read, not run).
- **For the eight names:** the tests in `notes.rs`, `native/crates/eess-seam/tests/seam/py.rs`, a sabotage row of eess-py's, and the
  example in `packages/py/README.md`.

### Whom it does not reach

Most rules that I could count, by the text of rule files in other projects on this machine, are run by `.check()` in a test. About
ten projects do that, and about five hand their rules to the command. A green `.check()` prints nothing, and stays so. (`checkAll()` ends in the code that ends the command, so it would say the line.) Those
projects have `.violations().examined` to assert on, which the docs should say. A reporter for a test runner is another feature.

### To decide

1. The line, on by default in the terminal and for GitHub, names the eight rules that looked at the smallest part. Advice: yes, and
   for eess-py too, in the place of its one.
2. Every rule in `--format json`, `rules` after `violations`. Advice: yes, with no flag.
3. No flag for a list of every rule on the terminal. Advice: none until somebody asks, for the JSON has it.
4. The recorded runs stay as they are by a field like `says_held_back`, and tests of the shipped command hold the new output.
   Advice: yes.

### The pieces, in order

1. The kernel: the entry in the evidence, kept by a merge, and the note of it; `of` may be missing; `rules` last.
2. The line names eight.
3. `@nielspeter/eess` carries the entry, in npm; the Python host hands the evidence on whole already.
4. eess-ts gives it for each kind in the table.
5. eess-md, eess-gherkin, eess-crossvalidate and eess-mermaid give it, and eess-mermaid's own command says its notes.
6. `docs/cli.md`, and the instruction in `CLAUDE.md` that this record began with.

## Verification

- [ ] `check:arch`, `check:spec` and `check:family` print a success summary.
- [ ] The denominator responds to a dead glob — sabotage a selector to match
      nothing and the number drops. (This is the row that makes it a
      non-vacuity signal rather than a decoration; without it, close this as
      `won't-do` and keep the corrected `CLAUDE.md` instead.)
- [ ] `--format json` / `github` on stdout stays machine-clean; the summary is
      stderr, terminal-only.
- [ ] `CLAUDE.md` restored to describing the real behaviour.
- [ ] A run of eess-md's rules, through `eess check` and `eess-ts check`, says what each rule examined, on the terminal and in `--format json` (the 2026-12-28 entry above).
