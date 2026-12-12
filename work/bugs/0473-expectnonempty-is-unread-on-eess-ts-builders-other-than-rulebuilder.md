# Bug 0473: `.expectNonEmpty()` is unread on eess-ts builders other than `RuleBuilder`

## Status

- **State:** Draft — recorded 2026-10-18 from PR #236's review (testing). Read from the source; no red test yet.
- **Severity:** Low — the declaration changes no verdict on these builders, which is silent, but each
  of them already reports an empty selection by its own means; no false green is measured.
- **Origin:** self-found · PR #236's review, 2026-10-18.
- **Reported:** 2026-10-18

## Symptom

At the native cutover these builders are judged in eess-ts-native: slices() and smells already
decline `.expectNonEmpty()` by name (`crates/eess-ts-native/src/eval.rs` about line 1227); graphql
(`src/graphql/mod.rs` about line 87), tsconfig, the pair builder and crossProject (eval.rs about
line 1399) still accept it with no reader. The fix is a per-builder refusal there.

[Bug 0467](./fixed/0467-eess-ts-expectnonempty-does-nothing.md) made eess-ts read `.expectNonEmpty()` on a `.notExist()` rule, through the shared runner.
Several `TerminalBuilder` subclasses inherit the method but select by their own means:

- `SliceRuleBuilder`;
- `SmellBuilder`;
- `GraphqlRuleBuilder`;
- `TsconfigBuilder`;
- the pair builder;
- `CrossProjectBuilder`.

On these builders the flag has no reader that changes a verdict. A caller who declares it is told
nothing about whether it means anything there.

## Fix

Decide per builder whether the declaration has a meaning. Where it has none, refuse it with a
`TypeError`, as the `.expectEmpty()`/`.expectNonEmpty()` contradiction is refused, rather than
accepting it silently.

## Verification

- [ ] Red first: `.expectNonEmpty()` on one such builder over an empty selection changes nothing and says nothing
- [ ] Green: each builder either reads it or refuses it

Deferred: none
