# Bug 0688: a long Python chain aborts eess-py-native

## Status

- **State:** Fixed — 2026-12-12, on the branch `eess-py`: the chains Ruff's parser builds in a loop count
  toward the depth guard (`eess-py-native` patch 4), at every place it builds one (the enumeration below),
  so such a chain past about 100 levels is declined as `nested-too-deeply`. Fixed first for expressions;
  the second review of section A found the pattern parser's loop and the recovery of an or-pattern, fixed
  the same day. Not on `main` yet: it lands with [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), when eess-py merges into `main`.
- **Severity:** High — input a user can write killed the process (`panic = "abort"` in the release
  profile), against CLAUDE.md's rule that such input never panics. No library linked the crate yet, so no
  release shipped it.
- **Origin:** self-found · [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 5, before building its walks (lab finding
  6225, 2026-12-12); confirmed by the testing review of tasks 1–5 (2026-12-12).
- **Reported:** 2026-12-12 · **Fixed:** 2026-12-12 (on `eess-py`; the pull request that lands it)

## Symptom

`x = 1 + 1 + …` with a long enough chain aborts the process with "has overflowed its stack". So do
`f()()…`, `a.b.b…`, `a[0][0]…`, `case a.b.b…:` in a `match` statement, and an invalid or-pattern of a
million alternatives where a class or a complex number belongs (`case (1 | 1 | …)():`). Measured by the
testing reviews of section A (2026-12-12), release profile: a chain aborts between about 10,300 and
11,100 links on a 512 KiB thread, and between about 43,000 and 43,800 on the seam pool's 2 MiB thread; a
pattern chain at about 10,600 and 43,500. CPython 3.14 parses `a.b.b…` at 60,000 links and
`case a.b.b…:` at 20,000; the lab's finding 6225 measured 10,000 `+` aborting on 512 KiB and 50,000 of
each kind on 2 MiB.

## Reproduction

`native/crates/eess-py-native/tests/chains.rs`: each kind, a million links long, parsed on a 512 KiB
thread, the pattern shapes and the recovered or-patterns among them. Before the fix, from `native/`:

```text
$ cargo test -p eess-py-native --test chains
thread '<unknown>' has overflowed its stack
fatal runtime error: stack overflow, aborting
process didn't exit successfully: (signal: 6, SIGABRT: process abort signal)
```

## Root cause

[Spike 0687](../../spikes/0687-how-eess-py-survives-deeply-nested-python.md)'s guard (patch 3) counts
the parser's recursion, at the seven places Ruff's parser recurses. Ruff builds some trees in a loop
instead, each node wrapping the last, so the tree was as deep as the loop ran, and dropping it recursed
once per node (Ruff's generated drop glue). Searched in `vendor/ruff/ruff_python_parser/src/parser/` for
every place that builds an attribute, a call, a subscript or an operation (`grep -n -E
'Expr::(Attribute|Call|Subscript|BinOp)\(|ast::ExprBinOp \{'`), four build one around the last in a
loop:

- `expression.rs`, the loop of left-associative binary operators;
- `expression.rs`, the postfix loop of calls, subscripts and attributes;
- `pattern.rs`, `parse_attr_expr_for_match_pattern`, the attribute chain of a value pattern, a class
  pattern's name or a mapping key;
- `recovery.rs`, the fold that turns an invalid or-pattern into `|` operations.

The other hits build one node, or read nodes. A Ruff upgrade re-runs this search.

## Fix

Patch 4 (`vendor/ruff/ruff_python_parser/src/parser/mod.rs`, `expression.rs`, `pattern.rs` and
`recovery.rs`, each change marked `eess-py-native patch 4` and listed in the crate's `Cargo.toml`): each
recursion keeps the deepest level its tree reaches, and each link of the first three loops counts one
level above everything it holds. Past the depth the guard lets recursion reach, it stops the parse as
patch 3 does. A chain whose links parse an operand (`+`, subscripts) is declined at 100 links, as 100
unary minus signs are, and one whose links parse none (calls without arguments, attributes) at 101. The
recovery fold builds a balanced tree instead, as deep as the logarithm of the or-pattern's length: it
runs only on an invalid pattern, whose tree is never judged.

Parse time over CPython 3.14's standard library (624 files, 11.2 MB, the `quick` profile, alternating
builds with and without patch 4, best of 15 runs each, at a load of 6.6 to 7.7): 96.0 ms with it, 95.9
without; the medians of six rounds, 109 and 105.5 ms, are within that load's noise.

This declines long chains that CPython parses, as the guard already does for deep nesting. The lab
measured the deepest tree in 16,932 real files (the projects' trees and installed packages) at 63
levels, so no real file measured is declined. The other choice, an iterative drop patched into the
vendored tree with every later walk written without recursion, was rejected for that cost.

## Verification

- [x] Red test written first: `tests/chains.rs` aborted the test binary (SIGABRT) before patch 4, and
      passes after it.
- [x] The chains set (`native/conformance/cases/py-parse/chains`, inputs written by
      `record/py/chain_inputs.py`), recorded on CPython 3.12.15, 3.13.16 and 3.14.4, the pattern chain
      at 99, 100 and 101 links among them: 57 comparisons, 29 identical and 28 known, each known entry a
      decline where CPython parses, citing this record.
- [x] The search above, and 24 other long shapes at a million links each on a 512 KiB thread
      (comparison, `and`, `or`, implicit concatenation, `elif`, assignment targets, tuples, dicts,
      statements and decorators parse; string `+`, `**`, `|`, mixed operators, method chains, calls,
      `not`, `await`, conditional expressions, `lambda`, starred, walrus, slices and f-string chains are
      declined): none aborts. A shape sampled is not a loop found; the search is the check.
- [x] Each expression loop's count, taken out, fails `tests/chains.rs` (SIGABRT) or the chains set (the
      testing review's sabotage rows G6 and G7); the pattern loop's count and the balanced fold, taken
      out together, make `tests/chains.rs` abort (SIGABRT).
- [x] `cargo test -p eess-py-native` and `cargo clippy -p eess-py-native --all-targets -- -D warnings`
      green.

Deferred: the seam pool's explicit `stack_size` ([spike 0687](../../spikes/0687-how-eess-py-survives-deeply-nested-python.md)) → [plan 0686](../../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 23, the seam task.
