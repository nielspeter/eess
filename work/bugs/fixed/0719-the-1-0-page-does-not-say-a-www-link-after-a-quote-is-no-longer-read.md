# Bug 0719: the 1.0 page does not say a www link after a quote is no longer read

## Status

- **State:** Fixed — 2026-12-14, on `docs/0719-www-autolink`: the migration page names the change, and a test
  pins 1.0's reading.
- **Severity:** Low — 1.0's reading is GFM's and 0.19.0's was not; but a count of links a caller
  reads changed between them, and the release's list of changes does not name it.
- **Origin:** an adopter, comparing 0.19.0's link count with 1.0.2's (one link fewer on 1.0).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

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

1.0's reading is the GFM autolink grammar its parser follows (the vendored markdown parser's,
`native/crates/eess-md-native/vendor/markdown/src/construct/gfm_autolink_literal.rs`): a `www.` link
starts only at the start of a line, after whitespace, or after `*`, `_`, `~`, `(`, `[` or `]` (the GFM
spec names the first four; the parser adds the brackets). 0.19.0 found `www.` links with
`mdast-util-gfm-autolink-literal`, which takes any punctuation before one: a single or curly quote, a
colon and `<` lose their link on 1.0 as a quote mark does. Measured on eess-md 0.19.0 itself, on
`x [www.example.io] y, see:www.example.dev, ‘www.example.app’, <www.example.org> and 'www.example.net'`:
it read all five as external links at line 0, the curly quote's link taking the closing `’` into its
URL (`http://www.example.app’`); 1.0.2 reads only `http://www.example.io`, at its line. 0.19.0's line 0 for the two it alone read says they came from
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

Not a defect of 1.0's reading. The native engine reads links with its parser's GFM grammar; 0.19.0
also read `www.` addresses after any punctuation, outside the parser. No recorded case covers such an address, so the
difference was never decided against stock, and `docs/migrating-to-1.0.md` does not list it among the
findings that can change.

## Fix

The migration page names it, under "Findings that can change" (eess-md): where a bare `www.` address
is read as a link on 1.0, that one after any other punctuation, which 0.22 read at line 0, is no
longer a link, and the remedy: write the scheme, or an angle-bracket autolink. A test pins 1.0's
reading, in a table cell and in prose, after each kind of character, and the remedy
(`packages/md/tests/www-autolinks.test.ts`). It is a test, not a recorded case with a decided answer:
a decided answer is written by running the engine in the pull request that changes it, and this one
changes no engine. Corrected after the adopter-lens review: the first entry left out `[` and `]`, named
only a quote mark, gave no remedy and called the old release 0.19 where the page says 0.22.

## Verification

- [x] The page names it: `docs/migrating-to-1.0.md`, checked by `check:corpus` and `check:docs-code`.
- [x] The reading is pinned: `packages/md/tests/www-autolinks.test.ts`
      `it('where the grammar starts one, and not after other punctuation')` (the reproduction's
      addresses, a bracket, a colon, curly quotes, and the two remedies; 0.19.0's answer, which reads
      the punctuated ones at line 0, fails it).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
