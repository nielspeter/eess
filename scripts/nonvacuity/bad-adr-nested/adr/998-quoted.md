# ADR-998: Non-vacuity probe (a table in a blockquote)

NON-VACUITY FIXTURE — this ADR's `## Enforcement` table sits in a blockquote, and its single clause
claims **tier 9**. A table in a blockquote or a list item is one of the document's tables (bug 0292),
so the `adr/valid-tiers` check MUST report the row. Before the fix the table never reached the
document model: the ADR was reported as having no table, and the row was read by nothing. See
scripts/nonvacuity/bad-adr-nested.mjs.

## Status

Fixture (never a real decision).

## Enforcement

> | Clause                          | Tier | Mechanism                                  | Status |
> | ------------------------------- | ---- | ------------------------------------------ | ------ |
> | Deliberately invalid tier value | 9    | none — this row exists to fail valid-tiers | manual |
