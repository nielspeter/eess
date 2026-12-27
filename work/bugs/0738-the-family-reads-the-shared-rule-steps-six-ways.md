# Bug 0738: the family reads the shared rule steps six ways

## Status

- **State:** Draft — found by reading; the gaps below are measured by reading the readers.
- **Severity:** Medium — no wrong verdict is measured; the readers have drifted, so one plan can be
  read differently by two dialects, and a dialect moving onto the kernel's reader would change its
  answer for a plan it accepts today.
- **Origin:** self-found · the architecture review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 30 to 32 (its F4 and F5)
- **Reported:** 2026-12-15

## Symptom

The steps every builder shares (`that`, `and`, `should`, `andShould`, `because`, `rule`, `excluding`,
`expectEmpty`, `expectNonEmpty`, `expectAllExcluded`) are read by
`eess_kernel::recorded_rule::read_rule_steps`, which eess-py is the first and only user of
([spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) point 5). eess-gherkin
(`native/crates/eess-gherkin-native/src/plan.rs`), eess-mermaid (`native/crates/eess-mermaid-native/src/rules.rs`),
eess-md, eess-ts and eess-crossvalidate each read them their own way (`grep '"and" | "andShould"'`
finds six readers). The kernel's is the narrowest:

- `excluding()` keeps texts only and refuses a pattern, where eess-mermaid and eess-gherkin read
  `{regex, flags}` and `silent()` into the kernel's own `filters::Exclusion` (or a twin of it).
- `null` is refused where a plan leaves a value out ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4), where eess-gherkin's
  `optional_text` reads it as absent.
- `satisfy()`, a `RuleBuilder` step with one plan shape across the family (`{host, description, as}`),
  is left to each dialect.

And the assertion gate (no condition, a misplaced filter, no `.should()`: `assertion_less_violation`
with its advice) is written three times: `native/crates/eess-gherkin-native/src/builder.rs`,
`native/crates/eess-mermaid-native/src/rules.rs` and `native/crates/eess-py-native/src/plan.rs`.

**Since 2026-12-22** ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 112) the first of
these is closed for three of the six: the kernel's `read_exclusion` reads a text, a pattern and `silent()` into
`filters::Exclusion`, for `read_rule_steps` and so eess-py, and for eess-mermaid and eess-gherkin, whose twins are gone.
eess-ts, eess-md (which refuses `silent()`) and eess-crossvalidate read theirs still. Two readers more take an exclusion
in another shape, and are to go with the rest: `filtering` of a builder judged outside a plan
(`native/crates/eess-ts-native/src/outside.rs`), and `context_of`, the filters of a rule the host judged itself
(`native/crates/eess-seam/src/kernel.rs`), which is given `{ text }` where a plan writes the text.

## Reproduction

By reading the readers above. A red test is owed with the fix: one plan, read by each dialect, gives
the same `RuleSteps`.

## Root cause

The kernel's reader was written for its first user, with that user's current limits (eess-py took
`excluding()` texts until [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 112), and no record held the migration of the
others, which [spike 0695](../spikes/0695-how-an-eess-py-rule-reaches-the-engine.md) names as "its own work".

## Fix

Widen the kernel's reader to the family's: `excluding()` into `filters::Exclusion` with its silent
flag, a pattern refused by the dialect's hook rather than by the kernel; `satisfy()`'s plan shape read
once; a kernel helper over `RuleSteps<T>` for the assertion gate. Then move each dialect onto it, one
commit each, each dialect's recorded cases unchanged but where `null` is now refused (the record of
that change names [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4, whose row is still `pending`).

## Verification

- [ ] Red test written first: one plan through each dialect's reader.
- [ ] Each dialect's recorded cases unchanged, or each change named.
- [ ] `cargo test` of each crate touched, and the ratchets.

Deferred: none
