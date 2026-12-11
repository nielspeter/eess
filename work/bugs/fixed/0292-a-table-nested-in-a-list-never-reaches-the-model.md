# Bug 0292: a table nested in a list item or blockquote never reaches the document model, so no row rule sees it

## Status

- **State:** Fixed — 2026-12-09, in the native release (finding 6089): a table in a list item or a
  blockquote is one of the document's tables, under the headings open where its container is, after
  every top-level table, so a first-match consumer takes a top-level table where one matches.
- **Severity:** **High**, a **fail-open**. Rows in a nested table are invisible to every table consumer, and one silent path is measured: the md↔ts ADR citation binding skips a nested Enforcement table with no finding (`packages/crossvalidate/src/md-ts.ts` line 60 at 8595143), so a broken test citation in it passes. Where completeness is asserted, as in a correspondence that expects every row, the loss is loud instead. An earlier version rated this Medium, pending a measured silent path.

- **Origin:** self-found · architecture review of a markdown design
- **Reported:** 2026-09-13

## Symptom

At the native cutover tables are collected in eess-md-native from the root's children only (`crates/eess-md-native/src/model.rs` about line 177, and `adr.rs` `build` about line 109), as stock; the cited `document.ts`, `rows.ts`, `md-ts.ts` and `structure.ts` lines are calls into the engine.

`buildDocument` collects tables from the root's direct children only (`packages/md/src/model/document.ts` line 115 at 8595143, inside the loop at `packages/md/src/model/document.ts` line 109 at 8595143). A GFM table inside a list item or a blockquote is therefore absent from the document's tables, and every consumer of that list sees nothing:

- the row matcher (`packages/md/src/model/rows.ts` line 79 at 8595143);
- the ADR citation table lookup (`packages/crossvalidate/src/md-ts.ts` line 55 at 8595143);
- the table structure condition (`packages/md/src/conditions/structure.ts` line 40 at 8595143).

## Reproduce

```text
top.md
# Top

| Name | Value |
| ---- | ----- |
| a    | 1     |

quote.md
# Quote

> | Name | Value |
> | ---- | ----- |
> | b    | 2     |

list.md
# List

- item:

  | Name | Value |
  | ---- | ----- |
  | c    | 3     |
```

Measured on `main` at `2a2a503`:

| Document | The parser's tables | The document's tables | Rows matched for columns `Name`, `Value` (`matchTableRows`) |
| -------- | ------------------- | --------------------- | ----------------------------------------------------------- |
| top.md   | 1                   | 1                     | 1 (`a`)                                                     |
| quote.md | 1                   | **0**                 | **0**                                                       |
| list.md  | 1                   | **0**                 | **0**                                                       |

**The silent path, end to end.** `adrCitationsResolve` over the fixture project `packages/crossvalidate/tests/fixtures/citations`, reading `docs/adr/0001-good.md` and one ADR under test:

| ADR under test                                                    | Result                                                    |
| ----------------------------------------------------------------- | --------------------------------------------------------- |
| `docs/adr/0002-bad.md` as shipped (control)                       | a finding at line 5: `it('missing')` has no matching test |
| the same ADR with its whole Enforcement table inside a blockquote | **passes, no findings**                                   |

## The corruption that must produce a violation

A table must reach every table consumer wherever it sits: at top level, in a list item, or in a blockquote.

## A constraint on any fix

Two consumers take the first matching table:

- the ADR preset's table checks, which use `matchTableRows` in first mode;
- the ADR citation lookup.

If nested tables simply join the list in document order, a nested example table placed before the real one would win, and the real table would silently stop being checked. A fix must say which table first-match consumers take.

## Verification ledger

- [x] Nested tables reach neither the model nor the row matcher on `main`; the top-level control does.
- [x] Red tests, one per consumer, including a nested example table before a top-level real one, and a nested-only table — eess-md-native's model test (quote, list, and a quoted example before a real table, through `matchTableRows` first and all); the ADR preset and the md↔ts binding through the same model (finding 6089: the Symptom's quoted `0002-bad.md` reports `it('missing')` at line 5).
- [x] The fix.
- [x] A non-vacuity row on the nested shape — `corpus/adr-nested-table` (`bad-adr-nested.mjs`).

Deferred: none

## Related

- [0290](./0290-a-code-block-nested-in-a-list-is-never-checked.md): the same loop, for code blocks.
