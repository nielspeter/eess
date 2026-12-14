// Bug 0709: a links selection is written as tables and rebuilt by the host; each link as the whole
// view was, in its key order, owning its parts; alike links declined as before; `sourceEmpty` kept.
import { describe, it, expect } from 'vitest'
import { correspondence } from '@nielspeter/eess'
import { corpusFromText, links, resideInFolder, type MdLink } from '../src/index.js'
import { sentDuring } from './support/sent-to-engine.js'

const A = [
  '# A',
  '',
  '## One',
  '',
  '- [b](b.md) and [b](b.md)',
  '- > [x](https://x.y)',
  '',
  'é😀 [u](b.md)',
  '',
  '| x |',
  '|---|',
  '| [t](b.md) |',
  '',
  '<a href="b.md">h</a>',
  '',
  '[r][ref] [r][ref]',
  '[r][ref]',
  '',
  '[ref]: b.md#part',
  '',
].join('\n')
const B = '# B\n\n## Part\n\n[a](a.md) [a](a.md)\n'

function selected(): MdLink[] {
  const c = corpusFromText({ 'a.md': A, 'b.md': B })
  return [
    ...links(c).select({
      label: 'l',
      identify: (l) => ({ name: l.url, file: l.doc.file, line: l.line }),
    }).elements,
  ]
}
const reason = (f: () => unknown): string => {
  try {
    f()
    return 'no throw'
  } catch (e) {
    return String(Reflect.get(Object(e), 'message'))
  }
}

describe('a links selection read from tables (bug 0709)', () => {
  it('each selected link keeps the key order and the absent keys of the whole view', () => {
    const ls = selected()
    for (const l of ls) {
      const want = [
        'url',
        'text',
        'line',
        'external',
        ...(l.urlStart === undefined ? [] : ['urlStart', 'urlEnd']),
        ...('definition' in l ? ['definition'] : []),
        ...(l.blockPath !== undefined && l.blockPath.length > 0 ? ['block', 'blockPath'] : []),
        'sectionPath',
        'doc',
      ]
      expect(Object.keys(l)).toEqual(want)
    }
    const cell = ls.find((l) => l.text === 't')
    expect(cell !== undefined && 'block' in cell).toBe(false)
    const html = ls.find((l) => l.text === 'h')
    expect(html !== undefined && 'urlStart' in html).toBe(false)
  })

  it('a link after an astral character starts where JavaScript counts', () => {
    const u = selected().find((l) => l.text === 'u')
    const at = A.indexOf('(b.md)', A.indexOf('😀')) + 1
    expect([u?.urlStart, u?.urlEnd]).toEqual([at, at + 'b.md'.length])
  })

  it('each selected link owns its block, block path, section path and definition', () => {
    const ls = selected()
    const seen = new Set<unknown>()
    for (const l of ls) {
      for (const part of [
        l.block,
        l.blockPath,
        ...(l.blockPath ?? []),
        l.sectionPath,
        l.definition,
      ]) {
        if (part === undefined) continue
        expect(seen.has(part)).toBe(false)
        seen.add(part)
      }
      if (l.block !== undefined) expect(l.block).toStrictEqual(l.blockPath?.at(-1))
    }
  })

  it('a token asked of a link another selected link is just like is declined as alike, and only then', () => {
    const ls = selected()
    const token = resideInFolder('nowhere')
    // A document predicate asked of a link, as JavaScript may: answered by the link's selection.
    const ask = (l: MdLink) => (): unknown => {
      const test: unknown = Reflect.get(token, 'test')
      const answer: unknown =
        typeof test === 'function' ? Reflect.apply(test, token, [l]) : undefined
      return answer
    }
    const alike = ls.filter((l) => l.text === 'r' && l.line === 16)
    const unlike = ls.filter((l) => (l.text === 'r' && l.line === 17) || l.text === 'b')
    expect(alike).toHaveLength(2)
    for (const l of alike) expect(reason(ask(l))).toMatch(/holds another just like it/)
    for (const l of unlike) expect(reason(ask(l))).toMatch(/is not built natively/)
    const sameInB = ls.filter((l) => l.text === 'a')
    expect(sameInB).toHaveLength(2)
    for (const l of sameInB) expect(reason(ask(l))).toMatch(/is not built natively/)
  })

  it('a links selection over a corpus that loaded nothing says so, and a join over it is red', () => {
    const c = corpusFromText({})
    const side = (label: string) => links(c).select({ label, identify: (l) => ({ name: l.url }) })
    expect(side('l').sourceEmpty).toBe(true)
    let found = ''
    try {
      correspondence({ left: side('l'), right: side('r') })
        .should()
        .beComplete()
        .check()
    } catch (e) {
      const violations: unknown = Reflect.get(Object(e), 'violations')
      const first: unknown = Array.isArray(violations) ? violations[0] : undefined
      found = String(Reflect.get(Object(first), 'message'))
    }
    expect(found).toMatch(/loaded zero units/)
  })

  it('a links selection asks the engine for tables, once', () => {
    const c = corpusFromText({ 'a.md': A, 'b.md': B })
    const sent = sentDuring(() =>
      links(c).select({ label: 'l', identify: (l) => ({ name: l.url }) }),
    )
    expect(sent.filter((r) => r.includes('"kind":"selectTables"'))).toHaveLength(1)
    expect(sent.filter((r) => r.includes('"kind":"select"'))).toHaveLength(0)
  })
})
