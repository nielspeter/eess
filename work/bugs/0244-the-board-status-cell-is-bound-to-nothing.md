# Bug 0244: a board's status cell is bound to nothing, so the index can say Draft about work that shipped

## Status

- **State:** Draft — measured, **eight** wrong cells corrected by hand on the
  bugs board, no mechanism written. The mechanism is the fix and it is not
  built. (This bullet said "ten" until 2026-09-04; see the Symptom section, and
  note that the correction there had to be made twice before every copy of the
  number followed — which is the record's own argument for deriving it.)
- **Severity:** Medium — **a false green in the artifact a reader consults
  first.** Nothing about the code is wrong. What is wrong is the index: it said
  `🔴 Draft` about eight bugs that were fixed, merged and moved to `fixed/`.
  Every gate was green the whole time, because no gate reads the cell.
- **Origin:** self-found · closing
  [0242](./fixed/0242-a-waiver-on-a-non-anchor-file-silently-does-not-apply.md),
  when its own board row still read `🔴 Draft` after the record read `Fixed`.
- **Reported:** 2026-09-04
- **2026-12-23, the bug board:** the cell this record is about is gone from `work/bugs/BUGS.md`. The bug
  board is written from the records (`npm run bugs`), so its State is each record's own and cannot
  differ from it; two rows that said Draft over a closed or parked record went with the table (0692,
  0694). What this record still holds open is a board kept by hand: `work/plans/ROADMAP.md`.

## Symptom

`work/bugs/BUGS.md` is the board — the one artifact a reader opens to ask "what
is outstanding". Each row carries a status cell. Measured **at `HEAD`**, before
this record's hand-correction, across the 56 rows whose link already pointed into
`fixed/`:

| status cell              | rows  |
| ------------------------ | ----- |
| ``✅ Fixed → `fixed/` `` | 41    |
| **`🔴 Draft`**           | **7** |
| _(empty)_                | 6     |
| `🟢 Fixed`               | 2     |

Seven rows said `🔴 Draft` beside a record whose own header said
`**State:** Fixed` and whose file already sat in `fixed/`: 0219, 0224, 0231,
0232, 0239, 0240 and 0241. Four of those were fixed and merged in the two days
before this was noticed.

0242 is the eighth. Its row said `Draft` for the same reason but does not appear
in the count above, because at `HEAD` its link still read `./0242-…` rather than
`./fixed/0242-…` — the record moved in the same working tree that found this.
**Eight cells corrected by hand**, because there is nothing to correct them with.
After the correction the board reads 49 / 0 / 6 / 2 over the same 57 rows.

**Both of the numbers in this section were wrong in the first draft**, which said
"ten cells" and gave a mid-correction snapshot as if it were a measurement.
Enforcement review re-derived them and found both. Recorded rather than edited
away: in a record whose whole subject is a status nothing checks, two unchecked
numbers in the record itself are the same defect one level down, and that is the
most useful thing this record has to say about itself.

## What this mechanism would NOT have caught — [bug 0238](./fixed/0238-the-kernels-reason-free-waiver-promotion-is-untested.md)

Found closing [0238](./fixed/0238-the-kernels-reason-free-waiver-promotion-is-untested.md)
the day after this record was written, and it bounds the fix rather than
extending it.

0238's fix merged in PR #92 and its record stayed `Draft` in `work/bugs/` for a
day, with a board row that said `Draft` too. That looks like a ninth instance of
this record's defect. **It is not**, and the difference is the whole point: here
the board and the record **agreed with each other**, and both were wrong about
reality. Every case measured above is a board row disagreeing with its own
record.

So a correspondence between board and record — the mechanism this record
proposes — reports 0238 as perfectly consistent. It would have been green over a
fix that had already shipped.

The state nobody holds is "merged, but not closed", and it is not mechanically
knowable while a verification box legitimately remains open — 0238's `validate`
box was genuinely open, which is precisely why `findFinishedNotClosed` stayed
quiet and was right to. Whoever builds this record's fix should say plainly in
the rule's own description that it binds the board to the record and **not** the
record to reality, so the next reader does not mistake a green board check for
a closed-work check.

## Amendment 2026-09-12 — the gap is wider than the Status cell

This record and [0197](./0197-nothing-binds-a-board-status-to-the-records-state.md)
both scope the problem to the **Status** cell. On the branch that filed [bugs 0282](./rejected/0282-the-kit-teaches-a-state-vocabulary-its-own-gate-rejects.md)–0288, the same unbound-cell problem produced **three** wrong rows in cells neither record covers. The rows existed only in that branch's intermediate commits, so they are carried here by value:

| row  | cell     | the row said                                         | the record said                                |
| ---- | -------- | ---------------------------------------------------- | ---------------------------------------------- |
| 0287 | Severity | `Medium`                                             | `High`, raised the same day                    |
| 0284 | prose    | "a vocabulary in which nothing can ever be terminal" | retracted as measured false                    |
| 0286 | prose    | the four-backtick outer fence leaks                  | a bare one holds; only the wrapping form leaks |

An earlier version of this table listed a fourth: 0287's row saying "mdast already gets all seven shapes right", marked retracted as six of seven. The row was right and the retraction wrong ([0286](./fixed/0286-a-fenced-example-can-turn-the-close-checks-off.md)).

All three passed `check:corpus` throughout, because the bugs board gets
link-resolution only — the board-agreement machinery
(`scripts/check-corpus.mjs:460-474`) is built for the **proposals** board's
`Ruling` column and says so.

They were introduced by an author who had, on the same branch, filed and fixed another instance and written that a row disagreeing with its
record is "drift inside the bug tracker, which is the class this family exists to
catch". That author's own audit compared Severity cells and not prose, and reported clean.

**What this changes about the fix.** A mechanism scoped to Status closes one cell
of four. The Severity cell is derivable the same way Status is. The prose cell is
not derivable and never will be — but it is the cell that carried two of these three, and the only thing that catches it is a reviewer reading the row against the
record. That asymmetry belongs in the Fix section: derive what is derivable, and
say plainly that the prose cell stays manual, so nobody mistakes a green board
gate for a board that agrees with its records.

## Why no gate saw it

At the native cutover the board skip is in eess-md-native (`boardFiles` read in
`crates/eess-md-native/src/ledger_preset.rs`, about line 237; `packages/md/src/rules/ledger.ts` is
calls into the engine), and the one-direction `relations()` arm is
`crates/eess-kernel-native/src/host_rule.rs` (about line 714); nothing still binds a board cell to
its record.

`check:ledger` reads the records and **excludes the boards by construction.**
`boardFiles` is a skip list, not a check list — `notBoardFile`
(`packages/md/src/rules/ledger.ts` line 327 at 8595143) filters board documents out of the scan,
and `ledgerStats` skips them again when computing its denominator
(`packages/md/src/rules/ledger.ts` line 691 at 8595143).

That exclusion is correct on its own terms: a board is an index, not an item,
and scanning it as an item would report every row as a record missing a `State:`
line. The defect is that nothing was put in its place. So today:

- nothing binds the cell to the record's `**State:**` token,
- nothing binds the cell to which folder the file is in,
- nothing binds the strikethrough on the link to either, and
- the cell has **no fixed vocabulary at all** — `✅ Fixed → `fixed/``,
`🟢 Fixed`, `🔴 Draft`and empty are all in live use for records whose State
is`Fixed`.

`check:corpus` resolves the link, so a row can point at a real file, in the right
folder, and describe its state as the opposite of the truth. The link being valid
is exactly what makes the wrong cell credible.

## Why it matters

This is the honesty-at-close principle applied one level up, and the level that
gets read. A record in `fixed/` marked `Fixed` is honest; a board row saying that
same work is `Draft` is the index lying about it. The direction is the bad one —
**work that shipped reads as outstanding** — so a reader (or an agent picking up
"what's open") is sent to re-do finished work, and the count of open bugs anyone
quotes from this board is wrong.

It is also the shape this repo keeps catching in its own instruments: an
exclusion added for a good reason (`boardFiles`), never revisited, and the thing
it excluded left unchecked by anything else. Same as
[0189](./fixed/0189-adr-008s-preset-default-row-is-gated-over-a-changed-engine.md)
and [0238](./fixed/0238-the-kernels-reason-free-waiver-promotion-is-untested.md):
the check moved and the coverage did not follow.

## Reproduction

At `HEAD`, before any correction:

```
$ git show HEAD:work/bugs/BUGS.md > /tmp/bugs_head.md
$ awk -F'|' '/\(\.\/fixed\// && $5 ~ /Draft/' /tmp/bugs_head.md | wc -l
7
$ npm run check:ledger
✓ honesty at close — … 0 findings
```

Seven rows contradicting their own records, and the gate that owns close-out
honesty green beside them. That is the finding stated as an experiment.

The command reports 7 and not 8 because it can only see rows whose link already
points into `fixed/`, and 0242's did not yet. A row that is wrong in **two** ways
at once — stale cell and stale link — is invisible to a filter keyed on either
one. Worth stating, because it is the reason a hand-written probe is not a
substitute for the mechanism this record asks for.

## Fix (not built)

**This repo already built it — for one lane out of three.** `check:corpus`
resolves each `work/proposals/` row against its file and prints
`board agrees with each file`, with [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) vacuity guards at three levels: a
missing board, an unreadable board, and zero rows are each their own finding
(`scripts/check-corpus.mjs:423`). So the fix is not to invent a mechanism. It is
to ask why the proposals lane got one and the other two did not.

A board row is a **correspondence**: `board row ↔ record`, which is the kernel's
existing two-sided join (`correspondence()`), not a new mechanism. The clauses:

1. Every board row's status cell is drawn from a fixed per-lane vocabulary.
2. A row whose record carries a terminal `State:` token, or whose file sits in
   the lane's done folder, must say so — and the converse.
3. Neither side may be missing: a record with no row, and a row naming no record,
   are both findings. (`check:corpus` catches half of the second one today by
   resolving the link.)

**Clause 2 is blocked, and architecture review found the blocker.** Written as a
correspondence with `direction: 'both'`, clause 2's "and the converse" would not
be checked: `relations()` carries only the `direction !== 'right-to-left'` arm
(`packages/core/src/correspondence.ts` line 254 at 8595143), so `'both'` silently checks one
direction. That is [bug 0084](./0084-preserve-relations-right-to-left.md), still
open. Shipping clause 2 on top of it would produce a gate reading green over the
converse it promises in its own name — this record's complaint about
`boardFiles`, one level up and self-inflicted. Sequence behind 0084, or scope
clause 2 to left-to-right and say so in the rule's own description.

Also inherited, and worth knowing before this is built: `correspondence()`
findings set no `relatedFiles`, so a "row disagrees with record" finding will be
invisible under `--changed` from the record side — the same class as
[0239](./fixed/0239-a-cluster-finding-carries-one-file-so-diff-aware-drops-the-rest.md),
in the kernel.

Open, and genuinely open — not to be settled by whoever picks this up without
saying so:

- **Is the strikethrough part of the contract or decoration?** 47 rows strike the
  link and some closed rows do not. Binding it is defensible; so is declaring it
  cosmetic and binding only the cell.
- **Where does it live?** Two homes have a claim and they pull opposite ways.
  `honestyAtClose` already takes `boardFiles` and knows each lane's vocabulary,
  so it has every input and would keep one owner for close-out honesty. But the
  working implementation is in `check:corpus`, hand-written for proposals, and
  the cheap move is to generalise that over three lanes rather than write a
  second one. Generalising it also raises whether the proposals version should
  then move, which is a larger change than this record's severity justifies.

## Verification

- [ ] Red first: a fixture board with a closed record marked `Draft` must fail.
- [ ] The vocabulary clause fails on a cell outside the lane's set.
- [ ] A `check:nonvacuity` row, so an emptied implementation cannot stay green.
- [ ] The eight cells corrected by hand here are re-derived by the mechanism rather
      than assumed — a gate that passes only because someone already fixed the
      data proves nothing.

## Also measured, 2026-09-14 — the header is a hand-typed count too

The board's header line read `Updated: 2026-08-19 · Open: 46 (44 Draft · 2 Parked) ·
Fixed: 22`. Counted on disk the same day, before [bugs 0295](./fixed/0295-extend-and-implement-read-only-the-direct-clause.md)–0304 were filed: 95 open
(92 Draft, 3 Parked) and 76 in `fixed/` — 26 days and 54 fixed records behind. And
the 0281 row read `🔴 Draft` beside a record whose `State:` is `Parked`. Both were
corrected by hand in the change that filed 0295–0304, which is the kind of
correction this record says proves nothing. A mechanism for the cells should derive
the header's counts too: they are the same correspondence, summed.

## Related

- [0242](./fixed/0242-a-waiver-on-a-non-anchor-file-silently-does-not-apply.md) —
  the close-out that surfaced this; its own row was one of the eight.
- [0118](./fixed/0118-ledger-gate-skips-the-bug-lane.md) — the same class in the same
  gate: a lane was silently unscanned, and an unrecognised token disabled half the
  check rather than reporting.
- [0084](./0084-preserve-relations-right-to-left.md) — the blocker for clause 2
  above: `direction: 'both'` checks one direction. This record must sequence
  behind it or narrow its own promise.
- [0233](./fixed/0233-an-exclusion-that-suppresses-every-violation-is-silent.md) — an
  exclusion that turns a check off while the denominator still reads full. Here
  the exclusion is `boardFiles` and the denominator never counted boards at all.
