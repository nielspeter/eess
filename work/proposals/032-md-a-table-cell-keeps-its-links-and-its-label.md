# Proposal 032 — md: a table cell keeps its links and its label

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)
(its asks B and C, which that review found share one root cause) on 2026-12-02; not yet reviewed on
its own.
**Priority:** Low — no false green: the links are examined and a table-held label is reported absent.
What is lost is attribution: a link cannot be tied to its column, and a label written in a table
cannot be read as a field. B is the weakest of 029's asks: one adopter's convention.
**Origin:** inbound · consuming project, 2026-12-02 (through [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)).
**Affects:** `@nielspeter/eess-md` (the table model, `MdLink`, the field forms).

## Problem

eess-md flattens each table cell to text: "Cell text is flattened (bold/links become plain text); a
link's URL is not recoverable from a row" (`packages/md/README.md:128`). Two needs meet there:

- **C.** A link in a table cell is examined by `links()`, but nothing says which row or column it is
  in, so "every link in the `Owner` column resolves" cannot be written.
- **B.** A two-column label/value table (`| **Status** | Proposed |`, one label per row, the first one
  sitting in the header row) cannot be read as fields, so a status written that way is reported as
  absent.

## Evidence

Measured 2026-12-02 on `main` with `corpusFromText`:

- `doc.tables[0]` of the label table is `{ header: ["Status","Proposed"], rows:
[["Date","2026-01-02"],["Deciders","team"]] }`; `MdTable` keeps only trimmed text
  (`packages/md/src/model/document.ts:18-30`).
- `resolveFieldValue(doc, { label: 'Status' })` over all four forms returns `absent`, with the message
  `no Status field (…); it carries no wrapped label`. That sends the author to add a second field: the
  unread-label scan requires a colon (`packages/md/src/model/field-unread.ts:19-25`), so a table cell is
  never seen as a label it did not read.
- A link in a cell is examined by `links()` (examined 1), and joins to its row only by line, through
  `doc.tables[].rowLines`; the column cannot be recovered.

Not verified: [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md) called B's table "the MADR header". The review could not confirm that MADR
writes its header as a table, and this repository's MADR fixture uses a `## Status` section, so this
proposal does not claim it.

## Proposed API

One per-cell model, built once, serving both:

- **C, additive on the link side**, beside the existing `block` and `sectionPath` fields
  (`packages/md/src/model/links.ts:53`): `MdLink.cell?: { row: number; column: string }`, with
  `links().that().areInTableColumn('Owner')`. Not `MdRow.cells[i].links`: `MdRow.cells` is a published
  `readonly string[]` (`packages/md/src/builders/rows.ts`), so that shape is a break.
- **B, a fifth field form**, `'table'`: a two-column table whose left cell is the label, the header row
  included. Form and region stay separate axes: `region: 'header'` already says where, so `'table'`
  says only how the label is written.

## Alternatives considered

- **B as a `rows()` recipe.** Works only by bending the column patterns around the first label sitting
  in the header row, and cannot keep the value's links.
- **C through `rowLines` by hand.** What callers do; it gives the row and never the column.

## Acceptance criteria

- **C.** A link in the named column whose target does not resolve reds at its own line; a link in
  another column is not selected. A column name that matches no header in the corpus is a finding
  naming it (a renamed column on an absence rule would otherwise pass green), with a near miss reported
  as such. A cell past the header's width, a duplicate header (`| Name | Name |`) and an empty header
  each have a stated reading, and a cell the model cannot place is reported as one it cannot judge
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), never dropped.
- **B.** A table label is read as a field, and a status outside the allowed set reds at that row's line.
  A table label the caller did not ask for is reported as an unread `'table'` form whose fix is to add
  the form, and adding it clears the finding. A label off by case or spacing is the family's near miss.
  Whether `'table'` joins the structured forms is decided before the plan: if it does, corpora that
  pass today gain findings, and the changeset is **Breaking**.
- Non-vacuity: a fixture-tier row per capability with a sabotage that drops the cell reading; tier 1.

## Open questions

1. Whether `'table'` joins the structured forms (see Acceptance criteria).

## Scope

In: a cell's links and position, and a label written in a two-column table. Out: tables of more than
two columns as fields; changing `MdRow`'s published shape.
