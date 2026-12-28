# Bug 1078: an inner `#![allow(…)]` that gives a reason passes the lints that hold "never `#[allow]`"

## Status

- **State:** Draft. Measured on clippy 1.100.0, on this workspace, 2026-12-28.
- **Severity:** Low. No verdict of eess is touched: a rule of the native workspace is held by review where its text says a lint holds it. No such attribute is in our crates today.
- **Origin:** self-found · turning on `clippy::allow_attributes_without_reason` and `clippy::undocumented_unsafe_blocks` in `native/Cargo.toml`, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

`CLAUDE.md` says of the native engine "never `#[allow(…)]`", and `native/Cargo.toml` denies `clippy::allow_attributes`
to hold it. An inner attribute is not reported by that lint:

- `native/conformance/replay/gates.rs` began with `#![allow(dead_code)]` (a module two test crates share through
  `#[path]`), and `cargo clippy --workspace --all-targets -- -D warnings` was green with `allow_attributes` denied.
- With `clippy::allow_attributes_without_reason` denied too, that line is an error ("`allow` attribute without
  specifying a reason"), and it is now an `#![expect(dead_code, reason = "…")]`.
- Written as `#![allow(dead_code, reason = "…")]`, the same line passes both lints: measured by
  `cargo clippy -p eess-md-native --test gate_mutations -- -D warnings`, exit 0.

## Reproduction

In `native/`, change the first attribute of `conformance/replay/gates.rs` from `#![expect(` to `#![allow(`, keeping
its reason, and run:

```bash
cargo clippy -p eess-md-native --test gate_mutations -- -D warnings; echo "exit $?"
```

It prints no finding of ours and exits 0.

## Root cause

Not read in clippy's source. What is measured: `clippy::allow_attributes` reported nothing for an inner `#![allow(…)]`
at the head of a module file, with a reason or without one. Whether it reports an inner attribute anywhere else (a
crate's root, a block) was not measured.

## Fix

Not built, and not decided. Whatever reads attributes as text or as items can hold it: no `allow(` in an attribute
of a file of ours, inner or outer. Until then review holds it for an inner attribute that gives a reason.

## Verification

- [ ] Red first: an inner `#![allow(dead_code, reason = "…")]` planted in a file of ours fails the gate that is chosen; green without it.

Deferred: none
