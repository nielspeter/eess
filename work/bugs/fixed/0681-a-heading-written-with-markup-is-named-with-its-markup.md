# Bug 0681: a heading written with markup is named with its markup

## Status

- **State:** Fixed — 2026-12-09, in the native release: a heading answers to a name as written and as a
  reader sees it (text and inline code by value; raw HTML, images, breaks and footnote references left out, the
  link fragments' reading), wherever a section is named: `haveSection`, `areNamed`, `areInSection`,
  `haveSubsection`, `inSections`, a table's or a field's `section`, the ADR preset's Enforcement table. A section's
  `name` and `sectionPath` stay the text as written (eess-md-native's `model.rs` `answers`; the native-engine work's
  finding 6118). Reproduced 2026-12-02 on `main` at 001b6230 through the public eess-md entry.
- **Severity:** High — a false green: `sections(c).that().areNamed('Context').should().notExist()` over
  `` ## `Context` `` returns no finding, with 0 examined (measured by PR #354's method review). The other
  direction is a false red: a presence rule reports `missing section "Context"` for a section the reader
  sees. A scan of this repository's headings for these three forms was not run.
- **Origin:** self-found · the enforcement lens of [proposal 031](../../proposals/031-md-a-documents-sections-come-in-order-and-once.md)'s review (PR #353) (2026-12-02); reproduced before filing.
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

A section's name is its heading's text (`headingName`, `packages/md/src/model/document.ts` line 93 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/model.rs`), used by
`buildDocument` and the section index). The text keeps a code span's backticks on purpose, so that a
backtick-delimited citation stays one (`packages/md/src/model/document.ts` lines 76-78 at 8595143), and keeps a raw HTML
node's markup, which [spike 0574](../../spikes/0574-what-checking-a-link-fragment-needs.md) recorded. Link fragments already read heading text a
second way, with inline HTML left out ([bug 0136](./0136-link-fragments-are-never-checked.md), pinned by
`packages/md/tests/link-fragments.test.ts:173`), so the repository holds two readings of one heading.

## Fix

Not designed. Which inline markup a section name keeps is shared by `haveSection`, `areNamed`,
`areInSection` and the section-name scan, and the link-fragment reader has already decided it
differently, so the reading is decided once for all of them, including that one, against the backtick
choice's reason.

## Verification

- [x] Red first, through `haveSection` from the public entry: each of the three headings is the section
      `Context`, or is reported as a near miss naming its markup. _Done:_ each of the three headings is the section `Context`: `haveSection('Context')` reports none of
      them, `sections(c).that().areNamed('Context').should().notExist()` reports all three (eess-md-native's
      `host::tests_stock_bugs`, three tests, and the Reproduction on the native release's tree).
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none
