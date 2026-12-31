# Bug 0174: eess-ts reports a clean gate with no denominator

## Status

- **State:** Draft — both halves are built: the summary line (2026-08-21), and how much each rule looked at, in each dialect
  ([plan 1285](../plans/completed/1285-a-run-says-how-much-each-rule-looked-at.md), 2026-12-31). **One box is open:** the instruction in
  `CLAUDE.md` that this record is about. Its new text is written and handed to the owner, whose file it is, and this record closes in the
  change that takes it in. The link there is to this file, so the two move together.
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

[Plan 1285](../plans/completed/1285-a-run-says-how-much-each-rule-looked-at.md) has the design, the measurements and the phases. None
of the three ways above: the count goes with the rule's receipt, `looked` in its evidence, so the kernel's own builders and each preset
give it without a wider `RuleBuilderLike`. It is said as what a rule looked at, "2 of 293 modules", and not as a finding: how much is enough
only the author knows.

`docs/cli.md`, "How much each rule looked at", says what the lines can tell and what they cannot.

## Verification

- [x] `check:arch`, `check:spec` and `check:family` print a success summary.
- [x] The denominator responds to a glob that has come to match less: "and one that has shrunk is among them", in
      `packages/ts/tests/cli/what-each-rule-looked-at.test.ts`, has a rule that fell to one file, named in a run of 21. A selector that
      matches nothing is a finding of its own and was one before.
- [x] `--format json` and `github` on stdout stay machine-clean: the JSON is one document, `rules` a member of it. In `github` the lines
      stand on stdout, as notes do there; none is a workflow command.
- [ ] `CLAUDE.md` restored to describing the real behaviour. The text is written, and is with the owner.
- [x] A run of eess-md's rules, through `eess check` and `eess-ts check`, says what each rule examined, on the terminal and in
      `--format json` (the 2026-12-28 entry above): `packages/crossvalidate/tests/what-a-binding-looked-at.test.ts`, and
      `test_eess_check_says_how_many_each_side_holds` in `packages/crossvalidate/python/tests/test_correspondence.py`.
