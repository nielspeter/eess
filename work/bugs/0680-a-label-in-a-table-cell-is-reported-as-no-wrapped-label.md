# Bug 0680: a label in a table cell, a blockquote or a heading is reported as "no wrapped label"

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230 through the public eess-md entry; no red
  test yet. Record only.
- **Severity:** Low — fails closed: the field is absent, as eess-md reads fields. But the message is false
  about the document: it does carry a wrapped label, so the author is sent to add a second one.
- **Origin:** self-found · the enforcement lens of [proposal 032](../proposals/032-md-a-table-cell-keeps-its-links-and-its-label.md)'s review (PR #353) (2026-12-02); reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

When a field is absent, the message lists the wrapped labels the document does carry, so the author can
see a near miss. A label inside a table cell, a blockquote or a heading is never listed, and the message
says the document "carries no wrapped label". Measured with a misspelled `Stauts`, and with an `Owner`
label beside an absent `Status`:

| The document holds       | The message ends              |
| ------------------------ | ----------------------------- |
| `- **Owner:** me`        | `its labels: Owner`           |
| `> **Owner:** me`        | `it carries no wrapped label` |
| `## **Owner:** me`       | `it carries no wrapped label` |
| `\| **Owner:** \| me \|` | `it carries no wrapped label` |
| `> **Stauts:** Draft`    | `it carries no wrapped label` |

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs`:

```js
import { corpusFromText, resolveFieldValue } from './packages/md/dist/index.js'
const c = corpusFromText({ 'adr/a.md': '# A\n\n| **Status:** | Proposed |\n| --- | --- |\n' })
const doc = c.documents()[0]
console.log(
  resolveFieldValue(doc, { label: 'Status', forms: ['bold', 'plain', 'bold-line', 'heading'] }),
)
```

## Root cause

The hint (`packages/md/src/model/field-verdict.ts` lines 339-344 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/field_reading.rs`)) lists the labels `labelsOf` finds
(lines 190-197), which reads each prose line through `wrappedLabelOf` (`packages/md/src/model/label.ts` line 95 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-md-native/src/fields.rs`)).
Its pattern opens with `PREFIX` (`packages/md/src/model/label.ts` line 29 at 8595143), which accepts an indent and a list
marker only, so a line opening with `>`, `#` or a table's `|` never yields a label, and the hint falls
through to "carries no wrapped label".

## Fix

Not designed. The hint can list a label wherever it sits (a table cell, a blockquote, a heading), or say where the
labels it cannot read are, rather than that there are none. Reading such a label as a field is a feature, not this bug.

## Verification

- [ ] Red first, through `resolveFieldValue` from the public entry: the message names the label in a
      table cell, a blockquote and a heading.
- [ ] A document with no label at all still reads "carries no wrapped label".
- [ ] `npm run validate` green.

Deferred: none
