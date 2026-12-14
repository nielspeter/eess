// Bug 0698: `resolveLink` with the default options, on a corpus `corpus()` loaded, answers from what
// the engine answered for every link of a batch of documents and kept (`resolveLinksOf`): a pass over
// every link asks the engine a few times, not once a link. Each answer is the call's, compared whole;
// an answer read from a file outside the corpus is asked again; each call hands out its own answer.
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { appendFileSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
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
    '[h](#x) [a](a.md) [ax](a.md#x) [q](?q) [e]() [up](../) [zz](zz.md) [o](../out/x.md#later) [t](../out/x.txt#L3)\n'
  write('d/a.md', `# A\n\n## X\n\n${links}`)
  write('d/b.md', `# B\n\n${links}`)
  write('d/sub/c.md', '# C\n\n[a](../a.md#x) [n](../a.md#nope) [up](../) [zz](../zz.md)\n')
  for (let i = 0; i < 40; i++)
    write(
      `many/m${String(i)}.md`,
      `# M${String(i)}\n\n[next](m${String(i + 1)}.md) [b](../d/b.md#b)\n`,
    )
  write('out/x.md', '# Out\n')
  write('out/x.txt', 'one\n')
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const view = (t: ReturnType<typeof resolveLink>): string =>
  JSON.stringify({ ...t, doc: 'doc' in t ? t.doc.relPath : undefined })
/** The call itself: an option key, set to nothing, asks the engine with the default options. */
const single = (l: Parameters<typeof resolveLink>[0], c: Corpus): string =>
  view(resolveLink(l, c, { anchorRule: undefined }))
/** {@link view} of an answer read without assuming its shape. */
const viewOf = (t: unknown): string =>
  JSON.stringify(t, (k, v: unknown) => (k === 'doc' ? member(v, 'relPath') : v))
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
    let expected: string[] = []
    // The oracle asks the engine once a link: it is the call, not what the store kept.
    const asked = sentDuring(() => {
      expected = list.map((l) => single(l, c))
    })
    expect(asked.filter((r) => r.includes('"name":"resolveLink"'))).toHaveLength(list.length)
    for (const pass of [1, 2])
      expect(
        list.map((l) => view(resolveLink(l, c))),
        `pass ${String(pass)}`,
      ).toEqual(expected)
    expect(new Set(expected).size).toBeGreaterThan(10)
    // A copy of a link with `external` turned on answers as the call does.
    const internal = list.find((l) => !l.external)
    if (internal === undefined) throw new Error('no internal link')
    const flipped = { ...internal, external: true }
    expect(view(resolveLink(flipped, c))).toBe(single(flipped, c))
  })

  it('the first batch names the document asked of and the next, no more', () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md', 'many/*.md'] })
    const first = all(c)[0]
    if (first === undefined) throw new Error('no link')
    const sent = sentDuring(() => resolveLink(first, c))
    const batch = sent.find((r) => r.includes('"name":"resolveLinksOf"'))
    if (batch === undefined) throw new Error('no batch asked')
    const named: unknown = JSON.parse(batch)
    const docs = member(named, 'plan', 'chain', '0', 'args', '0')
    expect(Array.isArray(docs) ? docs.length : -1).toBe(2)
    expect(Array.isArray(docs) && docs[0]).toBe(first.doc.relPath)
  })

  it('a pass over every link asks the engine a few times, not once a link', () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md', 'many/*.md'] })
    const list = all(c)
    const outside = list.filter((l) => l.url.startsWith('../out/')).length
    const kind = (sent: string[], name: string) =>
      sent.filter((r) => r.includes(`"name":"${name}"`)).length
    const first = sentDuring(() => list.forEach((l) => resolveLink(l, c)))
    expect(list.length).toBeGreaterThan(80)
    // 43 documents in batches that double; each link read outside the corpus asked singly.
    expect(kind(first, 'resolveLinksOf')).toBeLessThanOrEqual(6)
    expect(kind(first, 'resolveLink')).toBe(outside)
    const again = sentDuring(() => list.forEach((l) => resolveLink(l, c)))
    expect(kind(again, 'resolveLinksOf')).toBe(0)
    expect(kind(again, 'resolveLink')).toBe(outside)
  })

  it('an answer read from a file outside the corpus is asked again, and sees the file as it is', () => {
    const c = corpus({ cwd: dir, roots: ['d/*.md'] })
    const out = all(c).find((l) => l.url === '../out/x.md#later' && l.doc.relPath === 'd/a.md')
    if (out === undefined) throw new Error('no link to out/x.md')
    const fragment = (): unknown => member(resolveLink(out, c), 'fragment', 'kind')
    expect(fragment()).toBe('absent')
    appendFileSync(join(dir, 'out/x.md'), '\n## Later\n')
    expect(fragment()).toBe('found')
    const txt = all(c).find((l) => l.url === '../out/x.txt#L3' && l.doc.relPath === 'd/a.md')
    if (txt === undefined) throw new Error('no link to out/x.txt')
    const before = view(resolveLink(txt, c))
    expect(before).toBe(single(txt, c))
    appendFileSync(join(dir, 'out/x.txt'), 'two\nthree\n')
    const after = view(resolveLink(txt, c))
    expect(after).toBe(single(txt, c))
    expect(after).not.toBe(before)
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

  it('options the engine refuses are refused, and none are the default', () => {
    const c = corpus({ cwd: dir, roots: ['d/**/*.md'] })
    const l = all(c).find((x) => x.url === '#x')
    if (l === undefined) throw new Error('no link to #x')
    const asJavaScript = (options: unknown): unknown => {
      const answer: unknown = Reflect.apply(resolveLink, undefined, [l, c, options])
      return answer
    }
    expect(() => asJavaScript([])).toThrow(/options/)
    expect(viewOf(asJavaScript(null))).toBe(single(l, c))
  })

  it('a document whose path a caller changed is answered as the engine reads it', () => {
    const c = corpus({ cwd: dir, roots: ['d/*.md'] })
    const l = all(c).find((x) => x.url === '#x' && x.doc.relPath === 'd/a.md')
    if (l === undefined) throw new Error('no link to #x')
    const expected = single(l, c)
    Reflect.set(l.doc, 'relPath', 'd/b.md')
    expect(view(resolveLink(l, c))).toBe(expected)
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

// Bug 0712: a Markdown file outside the corpus a link's fragment reaches is read once while it stays
// as it was (its length, time of change and inode), kept by the engine's held corpus; it was read and
// parsed again for every call. A changed file is read again, as bug 0698 has it, and a file changed
// less than two seconds ago is not kept, since a second change within the clock's grain would leave
// its stamp as it was.
describe('a file outside the corpus is kept while it is as it was (bug 0712)', () => {
  const OLD = new Date('2026-12-01T00:00:00Z')
  /** Writes `rel` and sets its time of change to `at`, or leaves it now. */
  const writeAt = (rel: string, text: string, at?: Date): void => {
    write(rel, text)
    if (at !== undefined) utimesSync(join(dir, rel), at, at)
  }
  const fragmentOf = (c: Corpus, url: string): unknown => {
    const link = all(c).find((l) => l.url === url)
    if (link === undefined) throw new Error(`no link ${url}`)
    return member(resolveLink(link, c), 'fragment', 'kind')
  }

  it('a file whose stamp is as it was is not read again', () => {
    write('k1/a.md', '# A\n\n[o](../o1/y.md#old)\n')
    writeAt('o1/y.md', '# Y\n\n## Old\n', OLD)
    const c = corpus({ cwd: dir, roots: ['k1/*.md'] })
    expect(fragmentOf(c, '../o1/y.md#old')).toBe('found')
    // The same length, its time of change put back: the stamp the engine kept.
    writeAt('o1/y.md', '# Y\n\n## New\n', OLD)
    expect(fragmentOf(c, '../o1/y.md#old')).toBe('found')
  })

  it('a file whose stamp changed is read again, its anchors with it', () => {
    write('k2/a.md', '# A\n\n[o](../o2/y.md#old)\n')
    writeAt('o2/y.md', '# Y\n\n## Old\n', OLD)
    const c = corpus({ cwd: dir, roots: ['k2/*.md'] })
    expect(fragmentOf(c, '../o2/y.md#old')).toBe('found')
    writeAt('o2/y.md', '# Y\n\n## New\n', new Date('2026-12-02T00:00:00Z'))
    expect(fragmentOf(c, '../o2/y.md#old')).toBe('absent')
  })

  it('a file changed less than two seconds ago is read again however it is stamped', () => {
    write('k3/a.md', '# A\n\n[o](../o3/y.md#old)\n')
    const now = new Date()
    writeAt('o3/y.md', '# Y\n\n## Old\n', now)
    const c = corpus({ cwd: dir, roots: ['k3/*.md'] })
    expect(fragmentOf(c, '../o3/y.md#old')).toBe('found')
    writeAt('o3/y.md', '# Y\n\n## New\n', now)
    expect(fragmentOf(c, '../o3/y.md#old')).toBe('absent')
  })
})
