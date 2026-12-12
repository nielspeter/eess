# Spike 0687: how eess-py survives deeply nested Python

Run 2026-12-12, 16:28 to 16:55, against a two-hour box: [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 3. It was
run and recorded in the eess-rust lab as its finding 6224 (on eess `main` c815dcc, scripts and results
in the lab's `proto/py-stack-guard-spike/`). This record carries its question, its measurements and
the decision into eess, so the code and the cases that rest on it cite a record this repository
holds. The numbers below are the lab's, as recorded that day.

## The question

Ruff's parser, vendored in `native/crates/eess-py-native/vendor/ruff`, recursed as deep as a source
nests, so a deep enough source aborted the process (the lab's finding 4126: `x = ` and 200,000 unary
`-`). Should eess-py stay alive with (a) Ruff's own `stacker` feature, which grows the stack on
demand, or (b) a depth guard patched into the parser, which declines a source past a depth?

## Measured

168 inputs: the lab's three from finding 4126, sweeps of seven forms from 50 to 200,000 levels,
indentation to 10,000 levels, and 13 mixes built to be the worst case. Each was parsed in its own
process, in the release profile, on a thread pool built as `eess-seam` builds its pools (2 MiB
threads), with CPython's tokenizer limits counted first.

|                                                                   | today (no guard) | (a) `stacker`                  | (b) guard at 100 levels |
| ----------------------------------------------------------------- | ---------------- | ------------------------------ | ----------------------- |
| inputs that abort                                                 | 47 of 155        | 16 of 155                      | 0 of 168                |
| inputs accepted that CPython refuses                              | 6 of 155         | 32 of 155                      | 0 of 168                |
| deepest chain of `-`, `not`, `lambda`, `**` or `if else` survived | 2,500 to 6,000   | 26,093 (aborts at 26,562)      | no bound: all declined  |
| crates added                                                      | none             | 4                              | none                    |
| `unsafe`                                                          | none             | 44 lines and 27 assembly files | none                    |
| parse time, 3,488 files, 19.4 MB                                  | 146 ms           | 147 to 149 ms                  | 147 to 148 ms           |

**Why `stacker` does not keep it alive.** It grows the stack for the parse, but the tree it returns is
as deep as the source, and dropping the tree recurses: the drop of 26,562 nested unary operators ran
out of the 2 MiB thread. Every later walk over the tree would hit the same wall. A guard bounds the
tree, so the drop and every walk are bounded once.

**CPython's limits.** CPython 3.12.15, 3.13.16 and 3.14.4 answer alike, `ast.parse` as `compile`:

| form                         | CPython accepts up to | one deeper                                                                  |
| ---------------------------- | --------------------- | --------------------------------------------------------------------------- |
| `(`, `[`, `f(` nested        | 200                   | `SyntaxError: too many nested parentheses` (its tokenizer)                  |
| indentation                  | 99 levels             | `IndentationError: too many levels of indentation`                          |
| f-strings nested             | 149                   | `too many nested f-strings` (3.14 adds "or t-strings")                      |
| `-`, `not`, `if else` chains | 5,966                 | `MemoryError: Parser stack overflowed - Python source too complex to parse` |
| `lambda`, `**` chains        | 2,983                 | the same `MemoryError`                                                      |

No depth count can reproduce CPython's `MemoryError` boundary: CPython charges 1 parser level for a
`-`, 2 for a `lambda`, 6 to 8 for a block, 24 to 30 for a bracket and 33 for an f-string, while Ruff's
parser counts 1 for each. The shallowest source CPython refuses as too complex is 186 levels deep by
Ruff's count.

**Real code.** The deepest real source by Ruff's count is 16 levels across 9,670 files of installed
packages and CPython's standard library, and 78 across 7,685 files of the projects' own trees (one of
Black's fixtures, which nests parentheses on purpose). A guarded parse, parse and drop together,
needs 39 to 123 KiB of stack, and 291 KiB for the worst f-string mix.

## Decided

Decided 2026-12-12 by the agent building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), under the owner's delegation of technical choices,
and overrulable: **option (b), a depth guard at 100 levels.** No crates and no `unsafe`; of the 168
inputs, none aborts and none is accepted that CPython refuses; parse time unchanged. 100 is above the deepest real
source measured (78) and below the shallowest source CPython refuses as too complex (186).

- **Patch 3** of `eess-py-native` makes Ruff's non-`stacker` `with_recursion` count depth: past 100
  it records `ParseErrorType::NestedTooDeeply`, skips to the end of the source, and returns.
- **CPython's three tokenizer limits** (200 open brackets, 100 indentation levels, 150 nested
  f-strings) are counted in the lexer the parser already runs, each with CPython's message per
  version. Counting them in a second lexing pass cost 31% of the parse time.
- **Deeper input is declined by name**, `nested-too-deeply`, never reported as a syntax error, since
  CPython's own answer there is to accept or to raise `MemoryError`.
- **A tokenizer limit wins over the decline**, wherever each is met, unlike the lab's recommendation
  (its finding 6224: "if the guard fires before a tokenizer limit in the same file, the decline wins").
  Decided when task 4 recorded CPython's order: CPython reports a tokenizer limit after an earlier
  syntax error (`limit-after-syntax-error`) and after a line 150 deep that eess-py declines and CPython
  parses (`limit-after-deep-line`); it stops first only at a line it finds too complex
  (`limit-after-too-complex-line`), which no depth eess-py counts can tell apart from the line 150
  deep. So eess-py follows the two recorded orders and gives the limit's syntax error in the third,
  where CPython refuses the file too. That third answer is pinned at the public entry
  (`native/crates/eess-py-native/tests/parse.rs`), until a decided answer can cite this record
  ([bug 0691](../bugs/0691-a-decided-answer-cannot-cite-this-repositorys-records.md)).

Built as [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 4. Three consequences were found later, beyond the 168 inputs:

- The guard counts only the parser's recursion. The chains Ruff's parser builds in a loop escaped it,
  in expressions and in `match` patterns, and a long one aborted: [bug 0688](../bugs/fixed/0688-a-long-python-chain-aborts-eess-py-native.md),
  fixed by counting their links.
- A long chain Ruff builds flat, such as 5,963 `elif` clauses, is too complex for CPython and judged by
  eess-py: [bug 0690](../bugs/0690-eess-py-judges-an-elif-chain-cpython-refuses-as-too-complex.md), open.
- The guard bounds the stack a parse needs, about 300 KiB; it does not choose the thread. A host can
  shrink a thread below that (`threading.stack_size()`, `RUST_MIN_STACK`). Keeping eess-py's requests
  in the seam's pool, and giving that pool an explicit `stack_size`, closes it; that is a change to
  `eess-seam`, recorded for [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s seam task (task 23), not built here.
