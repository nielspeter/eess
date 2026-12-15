// Bug 0719: a bare `www.` address is a link only where the GFM autolink grammar eess-md's parser follows
// starts one (the start of a line, after whitespace, or after `*`, `_`, `~`, `(`, `[` or `]`), in a
// table cell as in prose; after other punctuation (a quote, a curly quote, a colon) it is text.
// eess-md 0.19.0 also read those, at line 0. An address written with its scheme, or as an
// angle-bracket autolink, is a link after a quote too: the remedy the migration page gives.
import { describe, expect, it } from 'vitest'
import { corpusFromText, links } from '../src/index.js'

describe('a bare www address is a link where GFM starts one (bug 0719)', () => {
  it('where the grammar starts one, and not after other punctuation', () => {
    const c = corpusFromText({
      'a.md':
        '# A\n\n| x |\n| - |\n| on "www.example.com". |\n\nplain www.example.org, (www.example.net) and "www.example.edu"\n\n' +
        'x [www.example.io] y, see:www.example.dev, \u2018www.example.app\u2019 and "https://www.example.com/a" or <https://www.example.com/b>\n',
    })
    const read = links(c)
      .select({ label: 'l', identify: (l) => ({ name: l.url }) })
      .elements.map((l) => `${l.url} @${String(l.line)}`)
    expect(read).toEqual([
      'http://www.example.org @7',
      'http://www.example.net @7',
      'http://www.example.io @9',
      'https://www.example.com/a @9',
      'https://www.example.com/b @9',
    ])
  })
})
