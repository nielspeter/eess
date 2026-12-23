# Bugs — defect records

A **bug** is a concrete defect in the code or its specs — root cause + fix. It is
not a plan: a plan is work we chose to do, a bug is something that is already
wrong. A bug stands on its own; it needn't come from anywhere (`/bug`).

- **Origin.** Most bugs here are **self-found** — from a persona review, a gate,
  a spike, or a verification pass. Since 2026-08-12 some are **inbound**: filed
  by an agent in a consuming project against a published package. eess is
  private and has no support funnel, so an inbound record arrives as prose, not
  a case number.
- **Adopting an inbound bug.** It becomes ours only after we **verify every
  load-bearing claim against our own source or the registry** — an inbound
  report is evidence, not a finding. On intake it is renumbered into this
  sequence, its `Origin` records that it came from outside, and any material
  identifying the reporting project (its language, domain vocabulary, file
  names) is **re-sourced to our own corpus** — the reproduction has to stand on
  evidence a reader here can check. Where verification changes the record — a
  wrong premise, or a fix that cannot close in one PR — the change is stated in
  the record rather than made silently. A report we cannot verify is not filed
  as a bug.
- **Fixed** bugs move to `fixed/` in the same PR as the fix (`/close`).
- **Rejected** bugs move to `rejected/` — and are **never deleted**. A record
  whose premise did not hold is kept with the reasoning that killed it, so the
  same question is not re-litigated from scratch six weeks later.

### When is a bug fixed?

**When the fix is verified locally and merged.** The PR is the moment the bug is
fixed — the fix, its red-test-turned-green, and the record's move to `fixed/` all
land in that one merge. We do **not** hold a record open afterwards pending a
release, a deploy, or a production verification. If the fix later turns out to be
broken in use, that is a **new** bug with its own number, not this one reopening.

The same rule governs plans: a plan closes with its PR, never half-built. If a
work item cannot close in one PR, the item is wrong and gets **split** into ones
that can.

**Why it is stated out loud:** the alternative sounds more rigorous and is
strictly worse. A record held open for a post-merge verification is a record
nobody closes — the verification is never performed, so the item sits in limbo
indefinitely, not because anyone decided to keep it open but because no one
remembers it. Closing at merge puts every record in a terminal state on a known
day, and turns a later regression into a separately-prioritised new record
instead of an old one quietly reopening.

**So there is no waiting rung.** Nothing sits between `Ready` and `Fixed` — no
"deployed?", no "verified in prod", no "fixed but not closed". If something
genuinely must be observed after merge, that observation is its own record.

**State** — the same vocabulary as plans, so a row means what the record header
says:

| State      | Meaning                                                                           |
| ---------- | --------------------------------------------------------------------------------- |
| `Draft`    | filed; the claim is confirmed against the source; no red test written yet         |
| `Ready`    | the reproduction is mechanized — a red test exists and fails for the right reason |
| `Fixed`    | fix merged, record in `fixed/`                                                    |
| `Rejected` | premise didn't hold, or the behaviour is intended; record in `rejected/`          |
| `Parked`   | real, deliberately not acted on; carries the reason and what would reopen it      |

**Severity** — scaled to what this product claims, not to generic impact. eess's
whole promise is that a green gate means something, so the cardinal sin is a
check that passes while the drift it exists to catch is present:

| Severity   | Meaning                                                                                                                                  |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| **High**   | **false green** — a gate, rule, or documented snippet passes over drift it should catch; or the build / an adopter's first run is broken |
| **Medium** | **false red**, a missing capability, or an honesty gap between a stated claim and its actual mechanism                                   |
| **Low**    | comment or documentation drift with no runtime effect                                                                                    |

## Bug template

```markdown
# Bug NNNN: <title>

## Status

- **State:** Draft | Ready | Fixed | Rejected | Parked — <what has been established>
- **Severity:** High | Medium | Low
- **Origin:** self-found · <which review / gate / spike>
- **Reported:** YYYY-MM-DD · **Fixed:** YYYY-MM-DD (PR #NN)

Nothing gates these field names, and the lane drifted: `Priority`/`Found by` were
in use alongside `Severity`/`Origin` until a method review of PR #123 measured 12
records off-template. The **open** records were swept onto the template then.
Records already in `fixed/` keep the headers they closed with — a closed record
is history, and rewriting it to look like it always followed a convention is the
kind of tidying this lane exists not to do. One exception, made once, on 2026-12-23,
in the pull request that stopped the board's rows being written by hand: what only a record's row said
was written into the record, each line marked `from the board's row` with that date. The list of what
was carried over, and what was let go, is under "Board" below.

## Symptom

## Reproduction

## Root cause

## Why it matters <!-- only when the cost isn't obvious from the symptom -->

## Fix

## Verification

- [ ] Red test written first: <the test, and why it is red today>
- [ ] `npm run validate` green.

Deferred: none | <each deferral re-homed to a named owner>
```

> **Why `Severity` and `Origin` are lines of the record:** the board is written from them (below), so a
> record without them has an empty cell there. The template has had the two lines since 2026-08-12; a
> record that lacked one was given it from its row on 2026-12-23 (below). Where a line says "as the
> board's row carried it", the grade is a judgement made on the board (most of them at its rewrite of
> 2026-08-12), not something the record asserted of itself.

## Board — every bug, whatever its state

The board is not written here. `npm run bugs` writes it from the records, from each one's title and the
`State`, `Severity` and `Origin` lines under its `## Status`, into `reports/bugs-board.md` (a folder git
ignores, outside what the corpus gates read) and onto the terminal; CI puts the same table in the summary
of its `test` job. On GitHub, the folder is the board: [`work/bugs/`](.) holds the open records,
[`fixed/`](./fixed/) and [`rejected/`](./rejected/) the closed ones, each named by its number and title.

- **Filing or closing a bug edits the record and nothing else.** The table had a row for each record,
  written by hand, and every branch that filed or closed a bug edited it: two branches that each added
  a row at one place conflicted, whatever the rows said. Measured on 2026-12-23 by trial merges between
  the 11 branch heads then open, 55 pairs: this file conflicted in 44. No branch edits a table now.
- **The counts** by State are printed by `npm run check:ledger` on every run (its `by State` lines) and
  head the board; none is written down.

### What the rows held, and where it is now (2026-12-23)

The table had 645 rows for 654 records (nine records had no row). Each row was set beside its record
before the rows went.

**Carried into the records**, each line marked `from the board's row` and dated:

- `Severity`: 35 records that had no such line got their row's grade.
- `Origin`: 36 records that had no such line got their row's.
- `PR`: 21 records whose row named a pull request that the record named nowhere got a `PR` line.
- The grade of [0185](./fixed/0185-a-kernel-break-reaches-adopters-as-a-dialect-patch.md), High: its
  `Severity` line was a sentence with no grade.
- Three relations that only a row named, as an `Origin, as the board's row said it` line:
  [0314](./fixed/0314-the-function-rules-read-no-parameter-default.md) (split by the review of 0306),
  [0598](./fixed/0598-a-corpus-fixtures-terminal-run-checks-only-its-exit-code.md) (the review of 0597's
  fix) and [0538](./0538-a-metric-baseline-never-tightens.md) ([plan 0539](../plans/completed/0539-a-mention-of-a-record-is-a-link.md)'s ratchet).

**Kept here, because its record may not be edited:**
[0198](./fixed/0198-no-migration-path-from-ts-archunit.md) is pinned as a fold-era record. Its row said:
High; self-found · release-readiness assessment.

**Where row and record disagreed, the record stands**, and the board now says what the record says:
State of 0692 (the row said Draft, the record Fixed) and 0694 (Draft, Parked); Severity of 0329 (the row
Medium, the record Low), 0641 (Low, Medium), 0371 (n/a, Unknown) and 0260 (its record struck Low and
raised it to Medium, as its row said).

**Let go:**

- The one-line description beside each title, 645 sentences written by hand. In a sample of 44 rows read
  against their records, none held a decision or a ruling its record lacks; the other 601 were compared
  only by the records they name. They are in git's history (`git show afbd40f2:work/bugs/BUGS.md`).
- A severity for nine records that had none on the board either (0166 to 0173 and 0176), and an origin for
  the seventeen whose rows had three columns (0166 to 0182): nothing was there to carry.
- The marks of a row (a struck number, an emoji for the state): the folder and the `State` line say it.
