# Bug 1135: a replay that stops at an unlisted case names no pinned answer that changed

## Status

- **State:** Draft — recorded 2026-12-28 from the build of [plan 1094](../plans/completed/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md), which met it; the cause read in the three runners named below, and met by a run in one of them. No red test written.
- **Severity:** Low — no false green: the replay is red either way, and once every unlisted case is pinned the next run names the changed pins. What it does is give a false count: whoever reads the red run as the whole of what an engine change moved plans and reports on too few answers.
- **Origin:** self-found · pinning the answers that [ADR-028](../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) moved
- **Reported:** 2026-12-28
- **Scope:** the replays of the recorded cases, a tool of this repository's: no adopter runs one.

## Symptom

An engine change that moves cases with no pin and cases that have one. The replay of eess-ts's rule cases names the
first and says nothing of the second:

```
8 judged case(s) differ from the recorded answer and are not in known-differences.json; first: ["core__exclusion-comments-reach-every-condition#f3e0a4f6a976", …]
```

With those eight put on the known list, the same engine and the same cases answer eight more, each pinned under
another record:

```
core__exclusion-comments-reach-every-condition#3c7c8acd7941 (finding 6086): DECIDED ANSWER CHANGED: native no longer answers what finding 6086 decided; …
```

The first run was read as "95 answers moved", and 8 of the changed ones were not among them.

## Reproduction

In `native/`, on a change that moves both kinds:

1. `cargo test -p eess-ts-native --test conformance -- conformance`: the unlisted cases are named, no
   `DECIDED ANSWER CHANGED` line is printed.
2. Put each named case on `native/conformance/cases/eess-ts/known-differences.json` with any cause and run it again:
   the changed pins are named.

## Root cause

The runner asserts on the unlisted cases first, and only after it calls the check that reads the pins
(`KnownUse::check`, `native/conformance/replay/known.rs`), so the panic comes before that check runs. Read in
`native/crates/eess-ts-native/tests/conformance.rs`, `native/crates/eess-kernel-native/tests/kernel_cases.rs` and
`native/crates/eess-md-native/tests/md_cases.rs`. The replays of runs and of gates
(`native/conformance/replay/runs.rs`, `native/conformance/replay/gates.rs`) gather both into one list of failures and
do not have it. The other runners that call `KnownUse::check` were not read for this.

## Fix

Not decided. The likely one: these runners gather what is unlisted and what `KnownUse` finds, and fail once with both,
as the replays of runs and gates do.

## Verification

- [ ] Red first: a replay given one unlisted difference and one changed pin names both in one run.
- [ ] The other runners that call `KnownUse::check` are read for the same order.

Deferred: none
