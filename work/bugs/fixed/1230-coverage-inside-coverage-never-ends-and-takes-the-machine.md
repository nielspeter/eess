# Bug 1230: coverage inside coverage never ends, and takes the machine with it

## Status

- **State:** Fixed — `native/code-coverage/run.sh` refuses a shell that is instrumented already, runs once at a time on a
  machine, and outside CI within a ceiling on processes and memory
- **Severity:** High for whoever works on eess, none for who uses it: a development machine ran out of memory and had to be
  power-cycled, with what else ran on it.
- **Origin:** met · 2026-12-30, 01:14, on a machine where several agents built at once
- **Reported:** 2026-12-30

## Symptom

The kernel's first dump of 01:14 lists 10,293 processes named `cargo-llvm-cov`. They took all memory, the kernel ended other
programs one after the other, and the machine answered no more until it was power-cycled about seven hours later.

## Root cause

`cargo llvm-cov show-env` prints the variables that make each later `cargo` build instrumented: `RUSTC_WRAPPER` names
cargo-llvm-cov itself, and a wrapper that was set before is kept, to be called by it. Where a shell has those variables already,
a second `show-env` finds cargo-llvm-cov as "the wrapper that was set before". Each call of `rustc` then starts cargo-llvm-cov,
which starts cargo-llvm-cov, without end, each waiting for the next (`src/wrapper.rs` of cargo-llvm-cov 0.9.2, `set_env` and
`try_main`).

A script written by hand for one measurement did this: it took the variables, ran one crate's tests, which passed at 01:11:58,
and then called a second script that took them again. It called cargo-llvm-cov without `run.sh`. `run.sh` takes the variables in
a subshell for each command and never twice, but called from such a shell it would have done the same, and nothing kept two
runs of it apart. Read from the script, its log, the kernel's log and the tool's source; not repeated on purpose.

## Fix

In `native/code-coverage/run.sh`, before anything is built:

- a shell that is instrumented already is refused, with what to do;
- one run at a time on a machine, whatever worktree it is of: the others wait and say so;
- outside CI, four jobs, and a scope of systemd's with a ceiling of 1,000 processes and 12 GB, so that a run that goes wrong ends
  itself and nothing beside it. Where no such scope can be made, the script says so.

A script that calls `cargo llvm-cov` by itself has none of this: coverage is measured by `run.sh`, or read from what CI measured.

## Verification

- [x] Red first: `native/code-coverage/run.test.mjs`, with a `cargo` of the test's own that builds nothing. Its three tests fail on
      the script as it was, and pass now; CI runs them in the job `coverage`.
- [x] The merge of CI's coverage parts, which runs `run.sh`, is this pull request's own `coverage` job.
