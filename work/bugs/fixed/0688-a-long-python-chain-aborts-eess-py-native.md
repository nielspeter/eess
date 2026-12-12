# Bug 0688: a long Python chain aborts eess-py-native

## Status

- **State:** Fixed — 2026-12-12, on the branch `eess-py`: the chains Ruff's parser builds in a loop count
  toward the depth guard (`eess-py-native` patch 4), so a tree deeper than about 100 levels is declined
  as `nested-too-deeply` however it was built. Not on `main` yet: it lands with [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section A.
- **Severity:** High — input a user can write killed the process (`panic = "abort"` in the release
  profile), against CLAUDE.md's rule that such input never panics. No library linked the crate yet, so no
  release shipped it.
- **Origin:** self-found · [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 5, before building its walks (the eess-rust lab's finding
  6225, 2026-12-12); confirmed by the testing review of tasks 1–5 (2026-12-12).
- **Reported:** 2026-12-12 · **Fixed:** 2026-12-12 (on `eess-py`; the pull request that lands it)

## Symptom

`x = 1 + 1 + …` with a long enough chain aborts the process with "has overflowed its stack". So do
`f()()…`, `a.b.b…` and `a[0][0]…`. On a 512 KiB thread a chain of about 10,500 links aborts, and on the
seam pool's 2 MiB thread about 43,000. CPython 3.14 parses `a.b.b…` at 60,000 links and `1 + 1 + …` at
10,000.

## Reproduction

`native/crates/eess-py-native/tests/chains.rs`: each kind, a million links long, parsed on a 512 KiB
thread. Before the fix, from `native/`:

```text
$ cargo test -p eess-py-native --test chains
thread '<unknown>' has overflowed its stack
fatal runtime error: stack overflow, aborting
process didn't exit successfully: (signal: 6, SIGABRT: process abort signal)
```

## Root cause

[Spike 0687](../../spikes/0687-how-eess-py-survives-deeply-nested-python.md)'s guard (patch 3) counts
the parser's recursion, at the seven places Ruff's parser recurses. Ruff builds four kinds of chain in a
loop instead, each link wrapping the last: left-associative binary operators, calls, attributes and
subscripts. The guard never saw them, so the tree was as deep as the chain, and dropping it recursed
once per link (Ruff's generated drop glue).

## Fix

Patch 4 (`vendor/ruff/ruff_python_parser/src/parser/mod.rs` and `parser/expression.rs`, each change
marked `eess-py-native patch 4` and listed in the crate's `Cargo.toml`): each recursion keeps the
deepest level its tree reaches, and each link of a chain counts one level above everything it holds.
Past the depth the guard lets recursion reach, it stops the parse as patch 3 does. A chain whose links
parse an operand (`+`, subscripts) is declined at 100 links, as 100 unary minus signs are, and one
whose links parse none (calls without arguments, attributes) at 101.

This declines long chains that CPython parses, as the guard already does for deep nesting. The lab
measured the deepest tree in 16,932 real files (the projects' trees and installed packages) at 63
levels, so no real file measured is declined. The other choice, an iterative drop patched into the
vendored tree with every later walk written without recursion, was rejected for that cost.

## Verification

- [x] Red test written first: `tests/chains.rs` aborted the test binary (SIGABRT) before patch 4, and
      passes after it.
- [x] The chains set (`native/conformance/cases/py-parse/chains`, inputs written by
      `record/py/chain_inputs.py`), recorded on CPython 3.12.15, 3.13.16 and 3.14.4: 48 comparisons, 23
      identical and 25 known, each known entry a decline where CPython parses, citing this record.
- [x] 24 other long shapes at a million links each on a 512 KiB thread (comparison, `and`, `or`,
      implicit concatenation, `elif`, assignment targets, tuples, dicts, statements and decorators parse;
      string `+`, `**`, `|`, mixed operators, method chains, calls, `not`, `await`, conditional
      expressions, `lambda`, starred, walrus, slices and f-string chains are declined): none aborts.
- [x] `cargo test -p eess-py-native` and `cargo clippy -p eess-py-native --all-targets -- -D warnings`
      green.

Deferred: the seam pool's explicit `stack_size` ([spike 0687](../../spikes/0687-how-eess-py-survives-deeply-nested-python.md)) → [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 23, the seam task.
