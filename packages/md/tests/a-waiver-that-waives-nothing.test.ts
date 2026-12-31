import { describe, expect, it, vi } from 'vitest'
import { finishPreset, isArchRuleError, mergeCollectResults } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import {
  codeBlocks,
  corpus,
  corpusFromText,
  docs,
  links,
  parseCodeBlocks,
  pointers,
  type Corpus,
} from '../src/index.js'
import { adrEnforcement } from '../src/rules/adr.js'
import { tree } from './helpers/tree.js'

/**
 * ADR-028 in eess-md: a waiver comment that names a rule and waives nothing is an error of that rule
 * in every document of its corpus, one with no finding of the rule among them; a rule that `.check()`
 * or `.warn()` ends says it of the documents it examined something of (clause 7). The engine that judges
 * the rule names the documents that hold a waiver of it; the kernel's terminal, which has the receipt
 * and no corpus, reads those.
 */

const ID = 'demo/links'
const LEFT_OVER = `# Clean\n\n<!-- eess-exclude ${ID}: the page was missing once -->\n[b](./b.md)\n`
const IN_USE = `# In use\n\n<!-- eess-exclude ${ID}: the page comes later -->\n[gone](./gone.md)\n`
const B = '# B\n'
const STALE = 'This waiver waives nothing'

type Files = Readonly<Record<string, string>>

/** The same files as a corpus of the disk and as one of texts. */
const CORPORA: [string, (files: Files) => Corpus][] = [
  ['on disk', (files) => corpus({ cwd: tree(files), roots: ['**/*.md'] })],
  ['of texts', (files) => corpusFromText(files)],
]

/** `<document>:<line>` of each finding `run` throws or hands back that says a waiver waives nothing, and how many others. */
function said(run: () => unknown): { stale: string[]; others: number } {
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
  let found: readonly { file: string; line: number; message: string }[] = []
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
  const stale = found.filter((v) => v.message.startsWith(STALE))
  const name = (file: string) => /(?:docs|completed|adr)\/.*$/.exec(file)?.[0] ?? file
  return {
    stale: stale.map((v) => `${name(v.file)}:${String(v.line)}`),
    others: found.length - stale.length,
  }
}

describe.each(CORPORA)('a waiver that waives nothing, in a corpus %s (ADR-028)', (_where, of) => {
  const resolving = (c: Corpus, folder = 'docs/') =>
    links(c)
      .that()
      .satisfy({ description: `in ${folder}`, test: (l) => l.doc.relPath.startsWith(folder) })
      .should()
      .resolve()
      .rule({ id: ID })

  it('is an error in a document with no finding of the rule, at each terminal', () => {
    const c = of({ 'docs/a.md': LEFT_OVER, 'docs/b.md': B })
    const rule = () => resolving(c)
    const one = { stale: ['docs/a.md:3'], others: 0 }
    expect(said(() => rule().check())).toEqual(one)
    // `.warn()` cannot soften it.
    expect(said(() => rule().warn())).toEqual(one)
    expect(said(() => rule().violations())).toEqual(one)
  })

  it('…in a document the rule does not select, and in a frozen one, where the findings are for a run', () => {
    const c = of({
      'docs/a.md': '# A\n\n[b](./b.md)\n',
      'docs/b.md': B,
      'completed/c.md': LEFT_OVER.replace('./b.md', '../docs/b.md'),
    })
    expect(said(() => resolving(c).violations())).toEqual({
      stale: ['completed/c.md:3'],
      others: 0,
    })
    // Ended alone, a rule speaks of the documents that hold a link it examined.
    expect(said(() => resolving(c).check())).toEqual({ stale: [], others: 0 })
    expect(said(() => resolving(c).warn())).toEqual({ stale: [], others: 0 })
  })

  it('…beside a finding of the rule in another document, and one in use is no finding', () => {
    const c = of({ 'docs/a.md': LEFT_OVER, 'docs/b.md': B, 'docs/c.md': IN_USE })
    expect(said(() => resolving(c).check())).toEqual({ stale: ['docs/a.md:3'], others: 0 })
    const broken = of({ 'docs/a.md': LEFT_OVER, 'docs/b.md': `${B}\n[x](./x.md)\n` })
    expect(said(() => resolving(broken).check())).toEqual({ stale: ['docs/a.md:3'], others: 1 })
  })

  it('a waiver of another rule is not this rule’s, and one shown in a code block is none', () => {
    const c = of({
      'docs/a.md': LEFT_OVER.replaceAll(ID, 'demo/other'),
      'docs/b.md': `# B\n\n\`\`\`markdown\n<!-- eess-exclude ${ID}: an example -->\n\`\`\`\n`,
      'docs/c.md': '# C\n\n[b](./b.md)\n',
    })
    expect(said(() => resolving(c).check())).toEqual({ stale: [], others: 0 })
  })

  it('a rule that did not judge says nothing of its waivers', () => {
    const c = of({ 'docs/a.md': IN_USE, 'docs/b.md': B })
    expect(said(() => resolving(c, 'dcos/').check())).toEqual({ stale: [], others: 1 })
  })

  it('two rules of one id, each for a folder: in use where the two are finished together, and no error of the other alone', () => {
    const c = of({
      'docs/a.md': '# A\n\n[b](./b.md)\n',
      'docs/b.md': B,
      'completed/c.md': IN_USE,
    })
    const halves = [resolving(c), resolving(c, 'completed/')]
    for (const half of halves) {
      expect(said(() => half.check())).toEqual({ stale: [], others: 0 })
    }
    expect(said(() => halves[0]?.violations())).toEqual({ stale: ['completed/c.md:3'], others: 0 })
    const together = () => finishPreset(mergeCollectResults(halves.map((r) => r.violations())))
    expect(said(together)).toEqual({ stale: [], others: 0 })
  })

  it('a rule of documents, of pointers and of code blocks each says its own', async () => {
    const left = (id: string) => `<!-- eess-exclude ${id}: it was here once -->\n`
    const c = of({
      'docs/a.md': `# A\n\n${left('demo/docs')}\n${left('demo/pointers')}\n${left('demo/blocks')}\nSee \`src/a.ts:1\`.\n\n\`\`\`json\n{}\n\`\`\`\n`,
      // Nothing any of them examines but a document, which `docs()` leaves out by its folder.
      'completed/b.md': `# B\n\n${left('demo/docs')}\n${left('demo/pointers')}\n${left('demo/blocks')}\n`,
      'src/a.ts': 'export const a = 1\n',
    })
    const blocks = await parseCodeBlocks(c, {
      language: 'json',
      parser: {
        name: 'JSON.parse',
        version: 'v24',
        canaries: [{ text: '{', expect: 'invalid' }],
        parse: (texts) =>
          texts.map((text) =>
            text.startsWith('{}')
              ? { outcome: 'valid' }
              : { outcome: 'invalid', message: 'no JSON', line: null, remedy: 'mend it' },
          ),
      },
    })
    const rules = [
      docs(c)
        .that()
        .satisfy({ description: 'in docs/', test: (d) => d.relPath.startsWith('docs/') })
        .should()
        .haveTitle()
        .rule({ id: 'demo/docs' }),
      pointers(c).that().areLive().should().resolve().rule({ id: 'demo/pointers' }),
      codeBlocks(blocks).should().parse().rule({ id: 'demo/blocks' }),
    ]
    expect(rules.map((rule) => said(() => rule.check()))).toEqual([
      { stale: ['docs/a.md:3'], others: 0 },
      { stale: ['docs/a.md:5'], others: 0 },
      { stale: ['docs/a.md:7'], others: 0 },
    ])
    expect(rules.map((rule) => said(() => rule.violations()).stale)).toEqual(
      [3, 5, 7].map((line) => [`completed/b.md:${String(line)}`, `docs/a.md:${String(line)}`]),
    )
  })

  it("adrEnforcement says it of its own rules' ids, in a record with no finding", () => {
    const row =
      '| Clause | Tier | Mechanism | Status |\n| --- | --- | --- | --- |\n| a | 5 | review | manual |\n'
    const c = of({
      'adr/001.md': `# 1\n\n<!-- eess-exclude adr/valid-tiers: the tier was undecided once -->\n\n## Enforcement\n\n${row}`,
    })
    expect(said(() => adrEnforcement(c, { dir: 'adr/**' }))).toEqual({
      stale: ['adr/001.md:3'],
      others: 0,
    })
  })
})

describe('an example of a waiver that a page shows (bug 0291)', () => {
  const WAIVER = `<!-- eess-exclude ${ID}: why -->`
  const SLASHES = `// eess-exclude ${ID}: why`
  const shown = (text: string) => {
    const c = corpusFromText({ 'docs/a.md': `${text}\n\n[b](./b.md)\n`, 'docs/b.md': B })
    return links(c).that().areInternal().should().resolve().rule({ id: ID }).violations()
  }

  it.each([
    ['a fence', `# A\n\n\`\`\`markdown\n${WAIVER}\n\`\`\``],
    ['backticks', `# A\n\nWrite \`${SLASHES}\` above it.`],
    ['backticks in a quote', `# A\n\n> Write \`${WAIVER}\` above it.`],
    ['backticks in front matter', `---\ndescription: "\`${SLASHES}\`"\n---\n\n# A`],
    [
      'an id no rule holds',
      `# A\n\n> \`\`\`markdown\n> ${WAIVER.replace(ID, 'your/rule')}\n> \`\`\``,
    ],
  ])('in %s it is text', (_way, text) => {
    expect(shown(text)).toHaveLength(0)
    expect(shown(text).examined).toBe(1)
  })

  it.each([
    ['a fence in a quote', `# A\n\n> \`\`\`markdown\n> ${WAIVER}\n> \`\`\``],
    ['prose', `# A\n\nWrite ${SLASHES} above it.`],
    ['front matter', `---\ndescription: ${SLASHES}\n---\n\n# A`],
  ])('in %s it is read as one, and the finding says the way out', (_where, text) => {
    const found = shown(text)
    expect(found.map((v) => v.message.startsWith(STALE))).toEqual([true])
    expect(found[0]?.suggestion).toContain(
      'If the page shows it as an example, write it in backticks, or with an id no rule holds.',
    )
  })
})
