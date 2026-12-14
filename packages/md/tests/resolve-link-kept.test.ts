// Bug 0698: `resolveLink` with the default options, on a corpus `corpus()` loaded, answers from what
// the engine answered for every link of a batch of documents and kept (`resolveLinksOf`): a pass over
// every link asks the engine a few times, not once a link. Each answer is the call's, compared whole;
// an answer read from a file outside the corpus is asked again; each call hands out its own answer.
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { appendFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { corpus, links, resolveLink } from '../src/index.js'
import type { Corpus } from '../src/corpus.js'
import { sentDuring } from './support/sent-to-engine.js'

let dir = ''
const write = (rel: string, text: string): void => {
  mkdirSync(join(dir, rel, '..'), { recursive: true })
  writeFileSync(join(dir, rel), text)
}
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-resolve-link-kept-'))
  // A link's answer depends on the document it is written in: `#x` and `a.md#x` are the document
  // itself in d/a.md and another document from d/b.md (spike 0702's counterexamples).
  const links =
    '[h](#x) [a](a.md) [ax](a.md#x) [q](?q) [e]() [up](../) [zz](zz.md) [o](../out/x.md#later)\n'
  write('d/a.md', `# A\n\n## X\n\n${links}`)
  write('d/b.md', `# B\n\n${links}`)
  write('d/sub/c.md', '# C\n\n[a](../a.md#x) [n](../a.md#nope) [up](../) [zz](../zz.md)\n')
  for (let i = 0; i < 40; i++)
    write(
      `many/m${String(i)}.md`,
      `# M${String(i)}\n\n[next](m${String(i + 1)}.md) [b](../d/b.md#b)\n`,
    )
  write('out/x.md', '# Out\n')
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const view = (t: ReturnType<typeof resolveLink>): string =>
  JSON.stringify({ ...t, doc: 'doc' in t ? t.doc.relPath : undefined })
/** The call itself: an option key, set to nothing, asks the engine with the default options. */
const single = (l: Parameters<typeof resolveLink>[0], c: Corpus): string =>
  view(resolveLink(l, c, { anchorRule: undefined }))
/** The value at `path` in `v`, read without assuming its shape. */
const member = (v: unknown, ...path: string[]): unknown =>
  path.reduce<unknown>(
    (at, k) => (typeof at === 'object' && at !== null ? Reflect.get(at, k) : undefined),
    v,
  )
const all = (c: Corpus) =>
  links(c).select({
    label: 'l',
    identify: (l) => ({ name: l.url, file: l.doc.file, line: l.line }),
  }).elements

describe('resolveLink keeps what the engine answered (bug 0698)', () => {
  it("each answer is the call's, compared whole, wherever the link is written", () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md', 'many/*.md'] })
    const list = all(c)
    const expected = list.map((l) => single(l, c))
    for (const pass of [1, 2])
      expect(
        list.map((l) => view(resolveLink(l, c))),
        `pass ${String(pass)}`,
      ).toEqual(expected)
    expect(new Set(expected).size).toBeGreaterThan(10)
  })

  it('a pass over every link asks the engine a few times, not once a link', () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md', 'many/*.md'] })
    const list = all(c)
    const first = sentDuring(() => list.forEach((l) => resolveLink(l, c)))
    expect(list.length).toBeGreaterThan(80)
    expect(first.length).toBeLessThanOrEqual(8)
    expect(
      sentDuring(() => list.forEach((l) => resolveLink(l, c))).filter((r) =>
        r.includes('"resolveLink'),
      ),
    ).toHaveLength(2)
  })

  it('an answer read from a file outside the corpus is asked again, and sees the file as it is', () => {
    const c = corpus({ cwd: dir, roots: ['d/*.md'] })
    const out = all(c).find((l) => l.url === '../out/x.md#later' && l.doc.relPath === 'd/a.md')
    if (out === undefined) throw new Error('no link to out/x.md')
    const fragment = (): unknown => member(resolveLink(out, c), 'fragment', 'kind')
    expect(fragment()).toBe('absent')
    appendFileSync(join(dir, 'out/x.md'), '\n## Later\n')
    expect(fragment()).toBe('found')
  })

  it('each call hands out its own answer', () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md'] })
    const zz = all(c).find((l) => l.url === 'zz.md')
    if (zz === undefined) throw new Error('no link to zz.md')
    const one = resolveLink(zz, c)
    expect(one.kind).toBe('missing')
    Reflect.set(one, 'kind', 'changed')
    Reflect.set(Reflect.get(one, 'tried'), 0, 'changed')
    const two = resolveLink(zz, c)
    expect(two.kind).toBe('missing')
    expect(member(two, 'tried', '0')).not.toBe('changed')
  })

  it('other options ask the engine each time', () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md'] })
    const l = all(c)[0]
    if (l === undefined) throw new Error('no link')
    const sent = sentDuring(() => {
      resolveLink(l, c, { tryExtensions: ['.md'] })
      resolveLink(l, c, { tryExtensions: ['.md'] })
    })
    expect(sent).toHaveLength(2)
  })
})
