import { describe, expect, it, vi } from 'vitest'
import { finishPreset, isArchRuleError, mergeCollectResults, silent } from '@nielspeter/eess'
import type { SilentExclusion } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import { corpusFromText, docs, links, type Corpus } from '../src/index.js'

/**
 * ADR-028 clause 6 in eess-md (bug 1124): an entry of `.excluding()` that matches no finding of its
 * rule is an error of that rule, and `silent()` with a reason declares that one may (bug 0918: this
 * dialect refused `silent()`). The engine that judges the rule hands its list on to the kernel's
 * terminal, which excludes.
 */

const ID = 'demo/links'
const SAID = 'This exclusion excludes nothing: '
const WHY = 'the page is written by the release, and only some corpora have it'

const corpus = (): Corpus =>
  corpusFromText({
    'docs/a.md': '# A\n\n[gone](./gone.md)\n',
    'docs/b.md': '# B\n\n[a](./a.md)\n',
    'notes/c.md': '# C\n\n[lost](./lost.md)\n',
  })

/** `silent()` as JavaScript, or a rule file written for 1.x, calls it: the type requires the reason, and the call does not. */
const {
  silent: asBefore,
}: { silent(this: void, pattern: string, reason?: string): SilentExclusion } = {
  silent,
}

const GONE = /gone\.md$/
const LOST = /lost\.md$/

const resolving = (folder: string, ...list: (string | RegExp | SilentExclusion)[]) =>
  links(corpus())
    .that()
    .satisfy({ description: `in ${folder}`, test: (l) => l.doc.relPath.startsWith(folder) })
    .should()
    .resolve()
    .excluding(...list)
    .expectAllExcluded()
    .rule({ id: ID })

/** What each finding `run` throws or hands back says excludes nothing, how many others, and stderr. */
function said(run: () => unknown): { stale: string[]; others: number; stderr: string } {
  let stderr = ''
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    stderr += String(chunk)
    return true
  })
  let found: readonly { element: string; message: string }[] = []
  try {
    const back = run()
    if (Array.isArray(back)) found = back
  } catch (err) {
    if (!isArchRuleError(err)) throw err
    found = err.violations
  } finally {
    spy.mockRestore()
    resetCommentSuppression()
  }
  const stale = found.filter((v) => v.message.startsWith(SAID)).map((v) => v.element)
  return { stale, others: found.length - stale.length, stderr }
}

describe('an entry of .excluding() that matches no finding, in eess-md (ADR-028)', () => {
  it('is an error at each terminal, beside one that is in use', () => {
    const rule = () => resolving('docs/', GONE, 'gone.md')
    for (const door of [() => rule().check(), () => rule().warn(), () => rule().violations()]) {
      expect(said(door)).toMatchObject({ stale: ["'gone.md'"], others: 0 })
    }
    expect(said(() => rule().check()).stderr).not.toContain('Unused exclusion')
    expect(said(() => resolving('docs/', GONE).check())).toMatchObject({ stale: [], others: 0 })
  })

  it('…of another builder too, in a rule that finds nothing', () => {
    const titled = docs(corpus())
      .should()
      .satisfy({ description: 'be here', evaluate: () => [] })
      .excluding('docs/old.md')
      .rule({ id: 'demo/docs' })
    expect(said(() => titled.check()).stale).toEqual(["'docs/old.md'"])
  })

  it('silent() with a reason declares it, and without one is told that a reason is missing', () => {
    const stated = resolving('docs/', silent(GONE, WHY), silent('gone.md', WHY))
    expect(said(() => stated.check())).toMatchObject({ stale: [], others: 0 })
    const bare = asBefore('gone.md')
    const unstated = resolving('docs/', GONE, bare)
    expect(said(() => unstated.check()).stale).toEqual(["'gone.md'"])
    expect(unstated.violations()[0]?.message).toContain('states no reason')
    resetCommentSuppression()
  })

  it('a rule that did not judge says nothing of its list', () => {
    expect(said(() => resolving('dogs/', GONE).check())).toMatchObject({ stale: [], others: 1 })
  })

  it('two rules of one id and one list, finished together: what one uses is in use', () => {
    const rules = (...more: string[]) =>
      ['docs/', 'notes/'].map((folder) => resolving(folder, GONE, LOST, ...more))
    const end = (over: ReturnType<typeof rules>) =>
      finishPreset(mergeCollectResults(over.map((r) => r.violations())))
    expect(said(() => end(rules()))).toMatchObject({ stale: [], others: 0 })
    expect(said(() => end(rules().reverse()))).toMatchObject({ stale: [], others: 0 })
    expect(said(() => end(rules('old.md')))).toMatchObject({ stale: ["'old.md'"], others: 0 })
    // Checked alone, a rule cannot know; its remedy does not say to delete what the other uses.
    const alone = rules()[0]
    expect(said(() => alone?.check()).stale).toEqual([String(LOST)])
    expect(alone?.violations()[0]?.suggestion).toContain(`If another rule shares the id '${ID}'`)
    resetCommentSuppression()
  })
})
