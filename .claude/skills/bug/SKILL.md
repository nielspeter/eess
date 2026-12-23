---
name: bug
description: "Author a bug for a concrete defect in the code — confirm it is really a bug, take the next free number, follow the house shape from the corpus, reproduce with a red test FIRST, then fix to green, and hand to /close. A bug stands on its own; it needn't come from anywhere."
argument-hint: '<one-line symptom>   e.g. /bug status markers not shown for offline nodes'
---

# Author a bug (red test first)

A **bug** is _something wrong in the code, right there_ — a concrete defect. It can
stand entirely on its own; it needn't come from a plan or a case. This is the short
lane: author → reproduce → fix → close. (If it's not wrong-right-now but needs a
_how_ worked out, that's a `/plan`. If it came from a customer, log the `/case`
first and let it spawn the bug.)

Read the _shape_ from the corpus: skim a couple of recent bugs in
[`work/bugs/`](../../../work/bugs/) (and `fixed/`) and the board
[`BUGS.md`](../../../work/bugs/BUGS.md). Match what's there — **the corpus is the
template.**

## Run

1. **Confirm it's really a bug.** Wrong behaviour in existing code → bug. Needs
   design/unknowns worked out → `/plan`. Small enough to just fix → say so.

2. **Take the next free number** — from **every lane, not just this one**:

   ```bash
   npm run next-number        # prints the next free number
   ```

   The corpus runs **one sequence per number width, shared across all lanes**:
   `work/plans/0100-…` and `work/bugs/0100-…` are the same number claimed twice.
   Scanning only `work/bugs/` hands out a number the plan lane already holds —
   the guard has to see both lanes to be a guard at all. If the helper is not
   installed, take `max + 1` over every numbered item under `work/**` (including
   terminal folders like `completed/` and `fixed/` — a closed item keeps its
   number).

3. **Write it in the house shape** at `work/bugs/NNN-slug.md` — symptom, repro,
   root cause, fix, plus a **verification** ledger. Header:
   `**State:** Draft — <free prose>`. Cite code as `path:line` (the corpus pointer
   gate grounds it). Where the board is kept by hand, put it on `BUGS.md`.
   Where the board is written from the records, no row is written: the record's own
   lines are its row. (eess does this for bugs: the template in its `BUGS.md` has
   `Severity` and `Origin` lines, and the command `npm run bugs` writes the board.)

4. **Reproduce with a RED test first.** Write a failing test that captures the
   defect _before_ touching the fix. This is the one discipline models skip — a fix
   with no red-first test can't prove it fixed anything.

5. **Fix to green.** Make the smallest change that turns the red test green; run the
   suite so nothing else regresses.

6. **Hand to `/close`.** When it's merged-and-green, `/close` walks the ledger, says
   the deferral count out loud, moves the file to `bugs/fixed/`, and runs the gates —
   don't do that by hand.

## Guard (the failure models actually have)

**Fixing before reproducing.** No red test first → you can't prove the defect
existed or that it's gone. Red, then green.

**Naming a record without linking it.** Every mention of another record (a plan,
bug, case, proposal, spike, refinement or ADR) is a relative Markdown link to its
file, every time it is named, not only the first:
`[bug 0338](../bugs/0338-slug.md)`, never a bare "bug 0338". A path to a document
is a link too, not a code span. Wherever a corpus gate reads the file, it checks a link on every run;
a bare number is checked by nothing and cannot be followed. Much of the existing corpus
names records in plain text — this is the one place not to copy it.
