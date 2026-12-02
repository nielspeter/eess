# Bug 0681: a heading written with markup is named with its markup

## Status

- **State:** Draft — reproduced 2026-12-02 on `main` at 001b6230 through the public eess-md entry; no red
  test yet. Record only.
- **Severity:** Medium — two directions. A presence rule reds on a section the reader sees
  (`missing section "Context"`); an absence or uniqueness rule over the name passes over it, a false green.
  No document in this repository is measured to be affected.
- **Origin:** self-found · the enforcement lens of a proposal review in PR #353 (2026-12-02); reproduced before filing.
- **Reported:** 2026-12-02

## Symptom

A heading that renders as "Context" is named, in `doc.sections`, with the markup around it:

| Heading as written           | Section name              |
| ---------------------------- | ------------------------- |
| `## <a id="ctx"></a>Context` | `<a id="ctx"></a>Context` |
| `` ## `Context` ``           | `` `Context` ``           |
| `## Context <!-- note -->`   | `Context <!-- note -->`   |

`docs(c).should().haveSection('Context')` reports `missing section "Context"` for each, and none is a
near miss of `Context`.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs`:

```js
import { corpusFromText, docs } from './packages/md/dist/index.js'
const c = corpusFromText({
  'a.md': '# A\n\n## <a id="ctx"></a>Context\n\nx\n',
  'b.md': '# B\n\n## `Context`\n\nx\n',
  'c.md': '# C\n\n## Context <!-- note -->\n\nx\n',
})
for (const d of c.documents())
  console.log(
    d.relPath,
    d.sections.map((s) => s.name),
  )
console.log(
  docs(c)
    .should()
    .haveSection('Context')
    .rule({ id: 'p' })
    .violations()
    .map((v) => v.message),
)
```

## Root cause

A section's name is its heading's text (`headingName`, `packages/md/src/model/document.ts:93`, used by
`buildDocument` and the section index), which keeps a raw HTML node's markup and, measured, a code span's
backticks. The rendered heading text drops both.

## Fix

Not designed. Which inline markup a section name keeps is shared by `haveSection`, `areNamed`,
`areInSection` and the section-name scan, so the reading is decided once for all of them.

## Verification

- [ ] Red first, through `haveSection` from the public entry: each of the three headings is the section
      `Context`, or is reported as a near miss naming its markup.
- [ ] `npm run validate` green.

Deferred: none
