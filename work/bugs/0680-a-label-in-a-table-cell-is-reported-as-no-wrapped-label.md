# Bug 0680: a label in a table cell is reported as "no wrapped label"

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230 through the public eess-md entry; no red
  test yet. Record only.
- **Severity:** Low — fails closed: the field is absent, as eess-md reads fields. But the message is false
  about the document: it does carry a wrapped label, so the author is sent to add a second one.
- **Origin:** self-found · the enforcement lens of a proposal review in PR #353 (2026-12-02); reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

`resolveFieldValue(doc, { label: 'Status' })` on a document whose only `Status` is
`| **Status:** | Proposed |` returns `absent` with `no Status field (read as bold, plain, bold-line,
heading); it carries no wrapped label`.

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

The hint (`packages/md/src/model/field-verdict.ts:339-344`) lists the labels `labelsOf` finds
(`:190-197`), which reads each prose line through `wrappedLabelOf`
(`packages/md/src/model/label.ts:95`). Its pattern is anchored at the line's start, past an optional
blockquote, list or heading marker, so a line opening with a table's `|` never yields a label, and the
hint falls through to "carries no wrapped label".

## Fix

Not designed. The message can say that a label sits in a table cell, which no field form reads, rather
than that there is none. Reading such a label as a field is a feature, not this bug.

## Verification

- [ ] Red first, through `resolveFieldValue` from the public entry: the message names the label in the
      table cell.
- [ ] A document with no label at all still reads "carries no wrapped label".
- [ ] `npm run validate` green.

Deferred: none
