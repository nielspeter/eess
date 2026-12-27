# Bug 1047: a class that begins with an exclamation mark is not negated, as `fnmatch` negates it

## Status

- **State:** Draft
- **Severity:** Medium. No engine is wrong by its oracle. A Python author who knows `fnmatch` writes `[!_]*` for "not an underscore" and gets the opposite files, with no word said: a rule over it examines other files than the author named, and a rule of absence over it can pass.
- **Origin:** review · the second and third looks of the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), and a measurement on `main` after them
- **Reported:** 2026-12-26

## Symptom

In a glob of eess, `[!_]` is the class that holds `!` and `_`; only `[^_]` is "none of these". Python's `fnmatch` and a
shell read `[!_]` as "not an underscore".

`except_handlers(p).that().reside_in("marks/[!_]*").catch_broadly().should().not_exist()` over `marks/!bang.py`,
`marks/_under.py` and `marks/plain.py` finds the handlers of `!bang.py` and `_under.py` and never looks at `plain.py`;
with `[^_]*` it finds those of `!bang.py` and `plain.py`. Both are recorded in `cases/py-rules/absence`, engine and
evaluator alike.

## What was measured

On `main`, the released family and the engine before the native cutover read `[!_]` identically, in eess-ts, eess-md and
eess-gherkin alike: as the class that holds `!` and `_` (`resideInFile('**/[!_]*.ts')` over `a.ts`, `_b.ts` and `!c.ts`
selects `!c.ts` and `_b.ts`; `[^_]` and `!(_)` select `!c.ts` and `a.ts`). picomatch negates a leading `!` in a class
only under `posix: true`, which eess never passed, and the kernel's reader is a port of that. So the family has one glob
dialect, picomatch's without `posix`; the kernel is right by its oracle, this is no regression, and the reader is not to
be changed.

The review first read it as the kernel's defect, because eess-py's reference evaluator, written again in the same pull
request, negated both `[!…]` and `[^…]`. The evaluator was the side that was wrong, and reads `[!…]` as the kernel does
now.

## Choices, none taken

- Say it in the documents only (`docs/python.md` has the sentence since this record).
- A note beside the verdict where a glob of a rule holds `[!`, as a dialect says what a verdict rests on.
- Refuse by name a glob that holds `[!` in a Python host's rule, with `[^…]` as what to write.

## Verification

- [ ] The choice is decided and recorded here; what it says to a Python author who writes `[!_]*` is held by a test through `rule.check()`.
