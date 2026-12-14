# Bug 0719: the 1.0 page does not say a www link after a quote is no longer read

## Status

- **State:** Draft — reported by an adopter on 1.0.2 (2026-12-14), reproduced the same day.
- **Severity:** Low — 1.0's reading is GFM's and 0.19.0's was not; but a count of links a caller
  reads changed between them, and the release's list of changes does not name it.
- **Origin:** an adopter, comparing 0.19.0's link count with 1.0.2's (one link fewer on 1.0).
- **Reported:** 2026-12-14

## Symptom

A bare `www.` address written right after a quote mark, such as `on "www.example.com".`, was read by
eess-md 0.19.0 as an external link (`http://www.example.com`) at line 0; 1.0.0 to 1.0.2 read no link
there. Measured on one document with the address after a quote, in a table cell and in prose, after a
space, and after `(`:

| written             | 0.19.0                           | 1.0.2    |
| ------------------- | -------------------------------- | -------- |
| `"www.example.com"` | `http://www.example.com`, line 0 | no link  |
| `"www.example.edu"` | `http://www.example.edu`, line 0 | no link  |
| ` www.example.org`  | `http://www.example.org`, line 7 | the same |
| `(www.example.net)` | `http://www.example.net`, line 7 | the same |

1.0's reading is GFM's: its autolink extension starts a `www.` link only at the start of a line, after
whitespace, or after `*`, `_`, `~` or `(`. 0.19.0's line 0 for the two it alone read says they came from
outside the parser's positions.

## Reproduction

```js
import { corpusFromText, links } from '@nielspeter/eess-md'
const c = corpusFromText({
  'a.md':
    '# A\n\n| x |\n| - |\n| on "www.example.com". |\n\nplain www.example.org, (www.example.net) and "www.example.edu"\n',
})
console.log(
  links(c)
    .select({ label: 'l', identify: (l) => ({ name: l.url }) })
    .elements.map((l) => `${l.url} @${l.line}`),
)
```

## Root cause

Not a defect of 1.0's reading. The native engine reads links with GFM's own rules; 0.19.0 also read
`www.` addresses GFM does not, outside the parser. No recorded case covers such an address, so the
difference was never decided against stock, and `docs/migrating-to-1.0.md` does not list it among the
findings that can change.

## Fix

Name it on the migration page, under "Findings that can change": a `www.` address after a quote mark
(or any character GFM does not start one after) is no longer read as a link. Add a recorded case, with
1.0's answer as a decided answer against stock, citing this record, so the reading cannot drift back
unseen.

## Verification

- [ ] The page names it; `check:corpus` and `check:docs-code` green.
- [ ] A recorded case holds the address after a quote, with its decided answer.

Deferred: none
