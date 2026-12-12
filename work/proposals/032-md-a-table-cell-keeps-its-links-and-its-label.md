# Proposal 032 — md: a table cell keeps its links and its label

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md) (its asks B and C) on 2026-12-02; reviewed the same day (Split and sequence): both asks Held, C first.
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
  unread-label scan requires a colon (`packages/md/src/model/field-unread.ts` lines 19-25 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-md-native/src/docs.rs`)), so a table cell is
  never seen as a label it did not read.

> **Corrected in review, 2026-12-02:** the stated cause is wrong: with the colon (`| **Status:** | Proposed |`) the message is the same; the leading `|` defeats the line anchor (see the Review).

- A link in a cell is examined by `links()` (examined 1), and joins to its row only by line, through
  `doc.tables[].rowLines`; the column cannot be recovered.

Not verified: [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md) called B's table "the MADR header". The review could not confirm that MADR
writes its header as a table, and this repository's MADR fixture uses a `## Status` section, so this
proposal does not claim it.

## Proposed API

One per-cell model, built once, serving both:

> **Corrected in review, 2026-12-02:** B and C share a table walk, not a model: B's data survives flattening, and what it needs is each cell's source span (see the Review).

- **C, additive on the link side**, beside the existing `block` and `sectionPath` fields
  (`packages/md/src/model/links.ts:33`): `MdLink.cell?: { row: number; column: string }`, with
  `links().that().areInTableColumn('Owner')`. Not `MdRow.cells[i].links`: `MdRow.cells` is a published
  `readonly string[]` (`packages/md/src/builders/rows.ts`), so that shape is a break.
- **B, a fifth field form**, `'table'`: a two-column table whose left cell is the label, the header row
  included. Form and region stay separate axes: `region: 'header'` already says where, so `'table'`
  says only how the label is written.

> **Corrected in review, 2026-12-02:** `MdRow` is declared in `packages/md/src/model/rows.ts:11`, not the builder.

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

> **Corrected in review, 2026-12-02:** field labels already compare ignoring case and runs of whitespace (`packages/md/src/model/fields.ts:27`), so a case near miss does not exist for any form.

- Non-vacuity: a fixture-tier row per capability with a sabotage that drops the cell reading; tier 1.

## Open questions

1. Whether `'table'` joins the structured forms (see Acceptance criteria).

## Scope

In: a cell's links and position, and a label written in a two-column table. Out: tables of more than
two columns as fields; changing `MdRow`'s published shape.

## Review — 2026-12-02

**Ruling: Split and sequence**

Reviewed by the architect, product and enforcement lenses. Two recommend this ruling; enforcement
recommends Ship with changes, on the condition that if B's decision is not taken now, C ships alone and B
stays held, which is this ruling. Every Evidence claim reproduced. C is generic, additive and close to
ready; B is one corpus's convention with a Breaking question and a reading that misreads this
repository's own tables.

**Corrections to this record.**

- "One per-cell model, built once, serving both" does not hold: B's data survives flattening (its header
  row is `["Status","Proposed"]`); what B needs is each cell's source span. B and C share a table walk, not
  a model.
- The stated cause of today's message is wrong: `| **Status:** | Proposed |`, with the colon, still reads
  "carries no wrapped label". The leading `|` defeats the line anchor (`packages/md/src/model/field-unread.ts` line 22 at 8595143) and
  `labelsOf` (`packages/md/src/model/field-verdict.ts` lines 190-197 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/field_reading.rs`)).
- "A label off by case or spacing is the family's near miss" contradicts the field model: labels compare
  ignoring case and runs of whitespace today (`fields.ts:27`; measured, `**STATUS:**` reads as `Status`).
- The `MdRow.cells` pointer names the wrong file.

**Critical.**

1. **The shared defect is [bug 0292](../bugs/fixed/0292-a-table-nested-in-a-list-never-reaches-the-model.md), uncited.** `doc.tables` holds top-level tables only, while `links()`
   walks every depth: measured, tables inside a blockquote or list item (21 here) and raw HTML `<table>`s
   are absent from `doc.tables`, their links still examined. A column rule built on `doc.tables` silently
   skips a broken link in a nested column, green while any top-level table has that header. C is built on
   one table walk at every depth, after [bug 0292](../bugs/fixed/0292-a-table-nested-in-a-list-never-reaches-the-model.md)'s fix or as its first phase.
2. **The promised sabotage cannot tell working from broken.** With the cell reading dropped, C's rule
   selects nothing and reds through the generic zero-examined floor; B's fixture becomes `absent` and reds
   too. Each row asserts its own rule id, message and line, with sabotages the floors cannot absorb (a
   column shifted by one; label and value swapped), one per failure path.

**Important.**

- **B's header-row reading misreads legend tables:** it would read `| State | Meaning |` on the bug
  board, the roadmap and the proposals board as fields (measured; every label-like two-column table here
  is a vocabulary table), and a document holding only a legend would pass `haveField` for `State`. B needs
  a defined reading (a bold label cell, as every other form requires a marker) and a source for it.
- **B's criteria settle its open question as Breaking:** an "unread `'table'` form" finding means joining
  `STRUCTURED_FORMS`, which adds findings beside valid fields and changes precedence; and `FieldForm` is a
  published output union (`MdTerm.form`, `FieldReading.form`), so a consumer's exhaustive `switch` stops
  compiling. A non-breaking `plain`-style hint is the alternative.
- **C's `{ row; column: string }` cannot express its own cases:** duplicate headers (16 tables here),
  empty header cells (40), header-row links. Carry a column index, accept `string | RegExp`, and refuse an
  empty name at the call. Unread links carry the cell too, or `asSeen` drops them.
- **The cell C cannot place is a link in a raw HTML table:** with an optional `cell` undefined there,
  `areInTableColumn` silently drops it. State it as cannot-judge ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), with a fixture.
- **No fifth column matcher, no second name scan:** match through the shared matcher [bug 0511](../bugs/0511-a-g-flagged-column-or-table-matcher-skips-tables.md) owns,
  register column names for the dead and near-miss finding as sections are, resolved against the rule's
  own documents, unsuppressable.
- **C's motivating example shows nothing new:** every internal link in a cell is already checked by
  `links().areInternal().should().resolve()`. Lead with what only a column can say (`notExist()` on one
  column, `haveLiveTargets()`, a `correspondence()` keyed on targets), and weigh the additive row-side
  member ("every row's ADR cell is a link"), which a link selector cannot express.

**Minor.** `row` numbering and a header-row link's row; a three-column status table's reading; examples
named ([ADR-022](../../adr/022-eess-mds-root-fixes-no-documents-shape.md)); a release line per capability; the Priority line overstates ("reported absent" only in
`.should()`; as a selector the document is silently left out).

### Disposition, per ask

| Ask                                 | Disposition | Condition                                                                                                                                                                                                                                                 |
| ----------------------------------- | ----------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **C** — a link knows its table cell | **Held**    | Unholds when built on one table walk at every depth (after or with [bug 0292](../bugs/fixed/0292-a-table-nested-in-a-list-never-reaches-the-model.md)), with a column index, the raw-HTML and unread cases stated, and one sabotage row per failure path. |
| **B** — a label written in a table  | **Held**    | Unholds when its reading has a source and a definition that does not misread legend tables, its value is read from the cell's source span, and its Breaking question (joining `STRUCTURED_FORMS`, widening `FieldForm`) is decided. Sequenced after C.    |
