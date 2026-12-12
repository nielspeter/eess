# Bug 0670: `findFinishedNotClosed`'s done-folder skip never fires

## Status

- **State:** Fixed — 2026-12-09, in the native release: the skip tests `` `/${doc.relPath}` `` against the
  slash-wrapped done folder, as the preset does, in `scripts/lib/finished-not-closed.mjs` and in
  eess-md-native's `cmd/ledger.rs` (the native-engine work's findings 0004 and 6089). Reproduced
  2026-11-28 at 8595143c (Node 24.22.0) with a counting harness over the live corpus and a one-record
  fixture.
- **Severity:** Low — no false finding today: every one of the 270 records read past the skip
  carries a terminal State, so the next line (`scripts/lib/finished-not-closed.mjs:159`) drops it.
  The skip matters only for a record whose folder and State disagree, and there it gives a second,
  wrong finding and counts a closed record in `examined`, the number the lane's vacuity guard reads
  ([ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md)).
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

`findFinishedNotClosed` means to skip a record that sits in its lane's done folder: "closed by
placement, whatever its header says — `honestyAtClose`'s `state-folder-mismatch` owns that
disagreement" (`scripts/lib/finished-not-closed.mjs` lines 146-149 at 8595143 (the file has changed since)). On the live corpus the skip never
fires:

```text
plans: 104 docs · doneFolders ["/completed/","/wont-do/","/archived/"] · line-148 skip fired 0 · preset's test would skip 72 · read past the skip 72 · of those counted in examined 0
bugs: 458 docs · doneFolders ["/fixed/","/rejected/"] · line-148 skip fired 0 · preset's test would skip 190 · read past the skip 190 · of those counted in examined 0
proposals: 29 docs · doneFolders ["/promoted/","/rejected/"] · line-148 skip fired 0 · preset's test would skip 8 · read past the skip 8 · of those counted in examined 0
the string line 148 searches for, given "/completed/": "//completed//"
```

On a record the skip exists for, a plan in `completed/` that still reads `State: Draft` with every
box ticked, the rule reports it and tells the reader to move it to the folder it is already in. It
also counts the record as examined:

```text
examined 1
ledger/finished-not-closed | work/plans/completed/0001-x.md | every one of this record's 2 ledger box(es) is ticked and none is open, but State is "Draft" — so the board counts finished work as outstanding. | Close it — set a terminal State (Done) and move it to the lane's done-folder — or, if something IS still owed, write that box down. A ledger with nothing open is a claim that nothing is.
```

`honestyAtClose` reports the same record once, as `ledger/state-folder-mismatch`. Spelled without
slashes (`doneFolders: ['completed']`), the skip fires: `examined 0 · ledger/finished-not-closed-examined-nothing`.

## Reproduction

In a worktree of 8595143c after `npm ci && npm run build` (7 s and 11 s here):

1. Counting harness: for each lane in `LANES`
   (`scripts/lib/ledger-lanes.mjs`), load the lane's corpus, then count how often line 148's
   expression, copied verbatim, is true, against the preset's test
   (`` `/${doc.relPath}`.includes(seg) ``, `packages/md/src/rules/ledger.ts` line 553 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/ledger.rs`)). For each record the
   preset would skip, it also counts whether `findState` gives a non-terminal State, which would
   bring the record into `examined`. Output above.
2. Fixture: one file `work/plans/completed/0001-x.md` under a temp `cwd`, containing
   `**State:** Draft` and `- [x] built` / `- [x] tested`. Run
   `findFinishedNotClosed([{ roots: ['work/plans/**'], cwd, doneFolders: ['/completed/'], states: ['Draft', 'Done'], terminalStates: ['Done'] }])`.
   Output above. `honestyAtClose` on the same corpus and options returns one
   `ledger/state-folder-mismatch`.

## Root cause

The lanes write a done folder as a slash-wrapped segment (`'/completed/'`,
`scripts/lib/ledger-lanes.mjs:36`, `:44`; `PROPOSAL_DONE_FOLDERS = ['/promoted/', '/rejected/']`,
`scripts/lib/proposal-ruling.mjs:106`). That is `honestyAtClose`'s convention: it tests
`` `/${doc.relPath}`.includes(seg) `` (`packages/md/src/rules/ledger.ts` lines 553 and 863 at 8595143).
`findFinishedNotClosed` takes the same `doneFolders` from `check:ledger`
(`scripts/check-ledger.mjs:105`) and wraps each in slashes again,
``doc.relPath.includes(`/${f}/`)`` (`scripts/lib/finished-not-closed.mjs` line 148 at 8595143), so it searches for
`//completed//`, which no path contains. Its own nonvacuity fixture (`scripts/nonvacuity/bad-finished-not-closed.mjs`)
passes no `doneFolders`, so nothing exercises the skip.

## Fix

Not designed. The obvious candidate is the preset's test, `` `/${doc.relPath}`.includes(f) ``, so
both directions of the ledger read one done-folder convention.

## Verification

- [x] Red first: the fixture above (a `completed/` plan, `State: Draft`, every box ticked) under
      `doneFolders: ['/completed/']` returns `ledger/finished-not-closed` and `examined 1` today;
      it must return no `finished-not-closed` finding and `examined 0`.
      _Done:_ `scripts/lib/finished-not-closed.test.mjs`, "a Draft in its done folder with every box
      ticked is skipped, not reported" (red on the old skip), beside "the same record in the live folder
      is reported finished-not-closed"; eess-md-native's `a_record_in_its_done_folder_is_skipped`.
- [x] On the live corpus the skip fires once for every record in a done folder (270 at 8595143c),
      and `check:ledger`'s output is otherwise unchanged.
      _Done-otherwise:_ `check:ledger` exits 0 with no finding on the native release's tree; the recorded
      gate runs whose answer the skip changes are listed differences (three, finding 6089).
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none
