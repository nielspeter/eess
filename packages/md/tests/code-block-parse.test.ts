import { describe, it, expect, vi } from 'vitest'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'
import { dedupeConfigFindings } from '@nielspeter/eess/internal'
import {
  corpus,
  codeBlocks,
  parseCodeBlocks,
  isArchConfigError,
  type CodeBlockParser,
  type CodeBlockVerdict,
  type ParsedCodeBlocks,
  DEFAULT_CODE_BLOCK_BUDGET,
} from '../src/index.js'

// Plan 0412: a code block parses with the parser the caller names.
const root = join(dirname(fileURLToPath(import.meta.url)), 'fixtures/code-block-parse')
const at = (dir: string) => corpus({ roots: [`${dir}/**`], cwd: root })

const INSTRUMENT = 'eess-md: code-block parser'

/** An `ArchConfigError` whose message matches: the class and the reason, both. */
const configError =
  (says: RegExp) =>
  (error: unknown): boolean =>
    isArchConfigError(error) && error instanceof Error && says.test(error.message)

/** A stub verdict per text: `BROKEN` on body line N is invalid at N; `UNKNOWN` is unrecognised. */
function judge(text: string): CodeBlockVerdict {
  if (text.startsWith('%%canary-unrecognised')) {
    return { outcome: 'unrecognised', message: 'not a diagram', remedy: 'declare a kind' }
  }
  const lines = text.split('\n')
  const broken = lines.findIndex((l) => l.includes('BROKEN') || l.startsWith('%%canary-invalid'))
  if (broken !== -1) {
    return { outcome: 'invalid', message: 'unexpected token', line: broken + 1, remedy: 'fix it' }
  }
  if (text.startsWith('UNKNOWN')) {
    return { outcome: 'unrecognised', message: 'no such kind', remedy: 'name a diagram kind' }
  }
  return { outcome: 'valid' }
}

function stub(overrides: Partial<CodeBlockParser> = {}): CodeBlockParser {
  return {
    name: 'stub',
    version: '1.0.0',
    canaries: [
      { text: '%%canary-invalid', expect: 'invalid' },
      { text: '%%canary-unrecognised', expect: 'unrecognised' },
    ],
    parse: (texts) => texts.map(judge),
    ...overrides,
  }
}

const rule = (parsed: ParsedCodeBlocks, id = 'test/parse') =>
  codeBlocks(parsed).should().parse().rule({ id })

describe('parseCodeBlocks + codeBlocks().should().parse() (plan 0412)', () => {
  it('passes a corpus whose every block is valid, examining each block of the language', async () => {
    const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser: stub() })
    const r = rule(parsed).violations()
    expect(r).toHaveLength(0)
    expect(r.examined).toBe(2)
  })

  it('reports an invalid verdict at the block line plus the verdict line', async () => {
    const parsed = await parseCodeBlocks(at('broken'), { language: 'mermaid', parser: stub() })
    const r = rule(parsed).violations()
    const invalid = r.find((v) => v.message.includes('unexpected token'))
    // The fence opens on line 3; BROKEN is body line 3, so Markdown line 6.
    expect(invalid?.line).toBe(6)
    expect(invalid?.file.endsWith('broken/c.md')).toBe(true)
    expect(invalid?.suggestion).toBe('fix it')
  })

  it('reports an unrecognised verdict with the parser remedy and never as a syntax error', async () => {
    const parsed = await parseCodeBlocks(at('broken'), { language: 'mermaid', parser: stub() })
    const r = rule(parsed).violations()
    const unrecognised = r.find((v) => v.message.includes('no such kind'))
    expect(unrecognised?.line).toBe(11)
    expect(unrecognised?.suggestion).toBe('name a diagram kind')
    expect(unrecognised?.message).not.toMatch(/syntax/i)
  })

  it('reports an invalid verdict with no inner line at the block line, saying the line is unknown', async () => {
    const parser = stub({
      parse: (texts) =>
        texts.map((t): CodeBlockVerdict => {
          const v = judge(t)
          return v.outcome === 'invalid' && !t.startsWith('%%') ? { ...v, line: null } : v
        }),
    })
    const r = rule(
      await parseCodeBlocks(at('broken'), { language: 'mermaid', parser }),
    ).violations()
    const invalid = r.find((v) => v.message.includes('unexpected token'))
    expect(invalid?.line).toBe(3)
    expect(invalid?.message).toMatch(/line inside the block is unknown/)
  })

  it('reports an invalid verdict whose line is outside the block at the block line, naming the value', async () => {
    for (const bad of [0, 99]) {
      const parser = stub({
        parse: (texts) =>
          texts.map((t): CodeBlockVerdict => {
            const v = judge(t)
            return v.outcome === 'invalid' && !t.startsWith('%%') ? { ...v, line: bad } : v
          }),
      })
      const r = rule(
        await parseCodeBlocks(at('broken'), { language: 'mermaid', parser }),
      ).violations()
      const invalid = r.find((v) => v.message.includes('unexpected token'))
      expect(invalid?.line).toBe(3)
      expect(invalid?.message).toContain(`the parser gave line ${String(bad)} for a 3-line block`)
    }
  })

  describe('the instrument: one finding per rule, with the pinned shape', () => {
    const cases: [string, Partial<CodeBlockParser>, RegExp][] = [
      [
        'a canary answered valid',
        { parse: (texts) => texts.map((): CodeBlockVerdict => ({ outcome: 'valid' })) },
        /canary 1 .*expected "invalid".*"valid"/,
      ],
      [
        'a parser that throws a bare error',
        {
          parse: () => {
            throw new Error('DOMPurify.addHook is not a function')
          },
        },
        /DOMPurify\.addHook is not a function/,
      ],
      [
        'a parser that returns too few verdicts',
        { parse: (texts) => texts.slice(1).map(judge) },
        /4 texts, 3 verdicts/,
      ],
      [
        'a verdict of undefined',
        { parse: (texts) => texts.map((t, i) => (i === 3 ? undefined : judge(t))) },
        /text 4 .*not a verdict/,
      ],
      [
        "a verdict { outcome: 'ok' }",
        { parse: (texts) => texts.map((t, i) => (i === 2 ? { outcome: 'ok' } : judge(t))) },
        /text 3 .*not a verdict/,
      ],
      [
        'an invalid verdict with an empty remedy',
        {
          parse: (texts) =>
            texts.map((t): CodeBlockVerdict => {
              const v = judge(t)
              return v.outcome === 'invalid' ? { ...v, remedy: '' } : v
            }),
        },
        /empty remedy/,
      ],
    ]
    for (const [name, overrides, says] of cases) {
      it(`reports ${name} as the instrument, once, never as a pass`, async () => {
        // A loose stub on purpose: the malformed cases return what no typed parser would.
        const parser: CodeBlockParser = stub(overrides)
        const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser })
        const r = rule(parsed).violations()
        const instrument = r.filter((v) => v.ruleId === INSTRUMENT)
        expect(instrument).toHaveLength(1)
        expect(instrument[0]).toMatchObject({
          rule: INSTRUMENT,
          ruleId: INSTRUMENT,
          element: 'stub@1.0.0',
          file: '',
          bypassFilters: true,
        })
        expect(instrument[0]?.message).toMatch(says)
        expect(instrument[0]?.suggestion).toBeTruthy()
      })
    }

    it('collapses two rules over one failed fact object to one finding after dedupeConfigFindings', async () => {
      const parser = stub({
        parse: () => {
          throw new Error('boom')
        },
      })
      const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser })
      const all = [...rule(parsed, 'a').violations(), ...rule(parsed, 'b').violations()]
      expect(all.filter((v) => v.ruleId === INSTRUMENT)).toHaveLength(2)
      const [merged] = dedupeConfigFindings(all).filter((v) => v.ruleId === INSTRUMENT)
      // Bug 0461: two hand-written rules over one failed parse, not an option's fan-out.
      expect(merged?.message).toContain('Reported 2 times in this run')
      expect(merged?.message).not.toMatch(/option|cannot enforce|one edit/)
    })

    it('two failures of one parser for two reasons are two findings in a run (bug 0420, part 2)', async () => {
      const failing = (cause: string) =>
        stub({
          parse: () => {
            throw new Error(cause)
          },
        })
      const one = await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser: failing('cause one'),
      })
      const two = await parseCodeBlocks(at('broken'), {
        language: 'mermaid',
        parser: failing('cause two'),
      })
      const all = [...rule(one, 'a').violations(), ...rule(two, 'b').violations()]
      const listed = dedupeConfigFindings(all).filter((v) => v.ruleId === INSTRUMENT)
      expect(listed.map((v) => /cause (one|two)/.exec(v.message)?.[0])).toEqual([
        'cause one',
        'cause two',
      ])
      expect(listed.some((v) => v.message.includes('Reported'))).toBe(false)
    })

    it('uses a structured failure remedy as the fix and maps its block index to a file and line', async () => {
      const parser = stub({
        parse: () => {
          throw Object.assign(new Error('worker exited'), {
            remedy: 'install the peer: npm i -D mermaid',
            blockIndex: 3,
          })
        },
      })
      const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser })
      const instrument = rule(parsed)
        .violations()
        .filter((v) => v.ruleId === INSTRUMENT)
      expect(instrument[0]?.suggestion).toBe('install the peer: npm i -D mermaid')
      // Texts are the two canaries, then the blocks: index 3 is the second block, a.md:10.
      expect(instrument[0]?.message).toMatch(/valid\/a\.md:10/)
    })
  })

  describe('the budget', () => {
    it('aborts the signal of a parser that never resolves, and reports the budget it ran out of', async () => {
      let aborted = false
      const parser = stub({
        parse: (_texts, { signal }) =>
          new Promise<readonly CodeBlockVerdict[]>(() => {
            signal.addEventListener('abort', () => {
              aborted = true
            })
          }),
      })
      const parsed = await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser,
        budget: { startUpMs: 40, perBlockMs: 0 },
      })
      expect(aborted).toBe(true)
      const instrument = rule(parsed)
        .violations()
        .filter((v) => v.ruleId === INSTRUMENT)
      expect(instrument).toHaveLength(1)
      expect(instrument[0]?.message).toMatch(/40 ms/)
      expect(instrument[0]?.message).toMatch(/caller/)
    })

    it('names the block a parser reports when it stops on the abort', async () => {
      const parser = stub({
        parse: (_texts, { signal }) =>
          new Promise<readonly CodeBlockVerdict[]>((_resolve, reject) => {
            signal.addEventListener('abort', () => {
              reject(
                Object.assign(new Error('stopped'), { remedy: 'split the block', blockIndex: 2 }),
              )
            })
          }),
      })
      const parsed = await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser,
        budget: { startUpMs: 40, perBlockMs: 0 },
      })
      const instrument = rule(parsed)
        .violations()
        .filter((v) => v.ruleId === INSTRUMENT)
      expect(instrument[0]?.message).toMatch(/valid\/a\.md:3/)
    })

    it('reports a synchronous parser that overruns, after it returns', async () => {
      const parser = stub({
        parse: (texts) => {
          const until = Date.now() + 30
          while (Date.now() < until) {
            // a synchronous parser cannot be interrupted
          }
          return texts.map(judge)
        },
      })
      const parsed = await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser,
        budget: { startUpMs: 5, perBlockMs: 0 },
      })
      const instrument = rule(parsed)
        .violations()
        .filter((v) => v.ruleId === INSTRUMENT)
      expect(instrument).toHaveLength(1)
      expect(instrument[0]?.message).toMatch(/budget/)
    })

    it('defaults to ten seconds of start-up and a quarter second a block, as frozen in the plan', () => {
      expect(DEFAULT_CODE_BLOCK_BUDGET).toEqual({ startUpMs: 10_000, perBlockMs: 250 })
    })
  })

  describe('configuration errors throw before anything is selected', () => {
    const bad: [string, Partial<CodeBlockParser>][] = [
      ['no name', { name: '' }],
      ['no version', { version: '' }],
      ['no canaries', { canaries: [] }],
    ]
    for (const [name, overrides] of bad) {
      it(`throws for a parser with ${name}, even over a corpus with no block of the language`, async () => {
        await expect(
          parseCodeBlocks(at('other-lang'), { language: 'mermaid', parser: stub(overrides) }),
        ).rejects.toSatisfy(isArchConfigError)
      })
    }

    it('throws for a fact object parseCodeBlocks did not build', () => {
      const forged: ParsedCodeBlocks = {
        language: 'mermaid',
        parser: { name: 'stub', version: '1.0.0' },
        blocks: [],
        failure: null,
        documentsLoaded: 1,
        documents: [],
        summary: () => '',
      }
      expect(() => codeBlocks(forged)).toThrow(/parseCodeBlocks/)
    })
  })

  describe('empty, in order', () => {
    it('reports no Markdown loaded even with expectEmpty declared', async () => {
      const parsed = await parseCodeBlocks(at('nothing-here'), {
        language: 'mermaid',
        parser: stub(),
      })
      const r = rule(parsed).expectEmpty().violations()
      expect(r.map((v) => v.message).join('\n')).toMatch(/source loaded zero units/)
    })

    it('reports files with no block of the language without expectEmpty, and passes with it', async () => {
      const parsed = await parseCodeBlocks(at('other-lang'), {
        language: 'mermaid',
        parser: stub(),
      })
      expect(
        rule(parsed)
          .violations()
          .map((v) => v.message)
          .join('\n'),
      ).toMatch(/examined zero units/)
      expect(rule(parsed).expectEmpty().violations()).toHaveLength(0)
    })
  })

  // ADR-019: a tag is compared in any letter case, and nothing else is normalised (bug 0426).
  describe('the language tag', () => {
    it('reads a block tagged Mermaid or MERMAID as mermaid', async () => {
      const parsed = await parseCodeBlocks(at('capitalised'), {
        language: 'mermaid',
        parser: stub(),
      })
      expect(parsed.blocks.map((b) => b.block.line)).toEqual([3, 8])
      expect(rule(parsed).violations().examined).toBe(2)
      expect(parsed.summary()).toMatch(/^2 mermaid blocks parsed with stub 1\.0\.0$/)
    })

    it("folds the caller's language too, and keeps the caller's spelling in messages", async () => {
      const parsed = await parseCodeBlocks(at('valid'), { language: 'MERMAID', parser: stub() })
      expect(parsed.blocks).toHaveLength(2)
      expect(parsed.summary()).toMatch(/^2 MERMAID blocks parsed/)
    })

    it('does not read a block tagged mmd as mermaid', async () => {
      const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser: stub() })
      expect(parsed.blocks.map((b) => b.doc.relPath)).not.toContain('valid/b.md')
      expect(parsed.blocks).toHaveLength(2)
    })

    it('does not read a block tagged json5 as json', async () => {
      const parsed = await parseCodeBlocks(at('other-lang'), { language: 'json', parser: stub() })
      expect(parsed.blocks.map((b) => b.block.line)).toEqual([3])
    })
  })

  it('narrows with a predicate and never widens past the parsed set', async () => {
    const parsed = await parseCodeBlocks(at('broken'), { language: 'mermaid', parser: stub() })
    const all = codeBlocks(parsed).should().parse().violations()
    const none = codeBlocks(parsed)
      .that()
      .resideInFile('**/nowhere.md')
      .should()
      .parse()
      .expectEmpty()
      .violations()
    expect(all.length).toBe(2)
    expect(none).toHaveLength(0)
    expect(none.examined).toBe(0)
  })

  // Second round: the review of PR #209.
  describe('after review', () => {
    const instrumentOf = (parsed: ParsedCodeBlocks) =>
      rule(parsed)
        .violations()
        .filter((v) => v.ruleId === INSTRUMENT)

    it('reports an invalid verdict in a block nested in a list at its own Markdown line', async () => {
      const parsed = await parseCodeBlocks(at('nested-invalid'), {
        language: 'mermaid',
        parser: stub(),
      })
      const invalid = rule(parsed)
        .violations()
        .find((v) => v.message.includes('unexpected token'))
      // The fence opens on line 5, inside the list item; BROKEN is body line 3, so line 8.
      expect(invalid?.line).toBe(8)
    })

    it('checks every canary against its own expected outcome, not only the first', async () => {
      const parser = stub({
        parse: (texts) =>
          texts.map((t): CodeBlockVerdict => {
            // The second canary must be unrecognised; this parser calls it invalid.
            if (t.startsWith('%%canary-unrecognised')) {
              return { outcome: 'invalid', message: 'x', line: 1, remedy: 'y' }
            }
            return judge(t)
          }),
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      )
      expect(found).toHaveLength(1)
      expect(found[0]?.message).toMatch(/canary 2 .*expected "unrecognised".*"invalid"/)
    })

    it('refuses a canary the parser is allowed to accept, before anything is selected', async () => {
      for (const canaries of [
        [{ text: 'BROKEN', expect: 'valid' }],
        [{ text: '', expect: 'invalid' }],
        [{ text: 'BROKEN' }],
      ]) {
        // A parser declared in JavaScript: eess-md cannot trust the canaries' types, so the
        // test sets them past the type checker.
        const parser = stub()
        Object.defineProperty(parser, 'canaries', { value: canaries })
        await expect(
          parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
        ).rejects.toSatisfy(configError(/is not a block the parser must reject/))
      }
    })

    it('reads each verdict once, so a verdict that changes on a second read still counts', async () => {
      const parser = stub({
        parse: (texts) =>
          texts.map((t) => {
            if (!t.includes('BROKEN')) return judge(t)
            let reads = 0
            return {
              get outcome() {
                reads += 1
                return reads === 1 ? 'invalid' : 'valid'
              },
              message: 'unexpected token',
              line: 3,
              remedy: 'fix it',
            }
          }),
      })
      const r = rule(
        await parseCodeBlocks(at('broken'), { language: 'mermaid', parser }),
      ).violations()
      expect(r.some((v) => v.message.includes('unexpected token'))).toBe(true)
    })

    it('freezes the result, so a failed parse cannot be edited into a pass', async () => {
      const parser = stub({
        parse: () => {
          throw new Error('boom')
        },
      })
      const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser })
      expect(Object.isFrozen(parsed)).toBe(true)
      expect(Object.isFrozen(parsed.blocks)).toBe(true)
      expect(parsed.blocks.every((b) => Object.isFrozen(b))).toBe(true)
      expect(Object.isFrozen(parsed.parser)).toBe(true)
      expect(Object.isFrozen(DEFAULT_CODE_BLOCK_BUDGET)).toBe(true)
      expect(() => Object.assign(parsed, { failure: null })).toThrow()
      expect(instrumentOf(parsed)).toHaveLength(1)
    })

    it('says in the summary that nothing was checked when the parser failed', async () => {
      const parser = stub({
        parse: () => {
          throw new Error('boom')
        },
      })
      const parsed = await parseCodeBlocks(at('valid'), { language: 'mermaid', parser })
      expect(parsed.summary()).toMatch(/^0 of 2 mermaid blocks checked: stub 1\.0\.0 failed .*boom/)
      expect(parsed.summary()).not.toMatch(/parsed with/)
    })

    it('passes an async parser that resolves valid verdicts', async () => {
      const parser = stub({ parse: async (texts) => Promise.resolve(texts.map(judge)) })
      const r = rule(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      ).violations()
      expect(r).toHaveLength(0)
      expect(r.examined).toBe(2)
    })

    it('awaits a thenable that is not a native Promise', async () => {
      const parser = stub({
        parse: (texts) => {
          // Not a native Promise: a plain object with a `then`, as a worker library might return.
          const inner = Promise.resolve(texts.map(judge))
          const thenable: PromiseLike<readonly CodeBlockVerdict[]> = {
            then: (onFulfilled, onRejected) => inner.then(onFulfilled, onRejected),
          }
          return thenable
        },
      })
      const r = rule(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      ).violations()
      expect(r).toHaveLength(0)
      expect(r.examined).toBe(2)
    })

    it('hands the parser the default budget: ten seconds plus a quarter second a text', async () => {
      let seen = -1
      const parser = stub({
        parse: (texts, { budgetMs }) => {
          seen = budgetMs
          return texts.map(judge)
        },
      })
      await parseCodeBlocks(at('valid'), { language: 'mermaid', parser })
      // Two canaries and two blocks.
      expect(seen).toBe(10_000 + 250 * 4)
    })

    it("hands the parser the caller's budget, start-up plus each text", async () => {
      let seen = -1
      const parser = stub({
        parse: (texts, { budgetMs }) => {
          seen = budgetMs
          return texts.map(judge)
        },
      })
      await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser,
        budget: { startUpMs: 100, perBlockMs: 7 },
      })
      expect(seen).toBe(100 + 7 * 4)
    })

    it('refuses a budget a timer cannot hold', async () => {
      for (const budget of [
        { startUpMs: Number.NaN },
        { startUpMs: -1 },
        { perBlockMs: Number.POSITIVE_INFINITY },
        { startUpMs: 1.5 },
        { startUpMs: 2 ** 31 },
      ]) {
        await expect(
          parseCodeBlocks(at('valid'), { language: 'mermaid', parser: stub(), budget }),
        ).rejects.toSatisfy(configError(/must be a whole number of milliseconds/))
      }
    })

    it('refuses an empty language', async () => {
      await expect(
        parseCodeBlocks(at('valid'), { language: '', parser: stub() }),
      ).rejects.toSatisfy(configError(/`language` is empty/))
    })

    it('waits out the grace for a parser that reports its block shortly after the abort', async () => {
      const parser = stub({
        parse: (_texts, { signal }) =>
          new Promise<readonly CodeBlockVerdict[]>((_resolve, reject) => {
            signal.addEventListener('abort', () => {
              // A worker reports asynchronously, after the abort has been delivered.
              setTimeout(() => {
                reject(
                  Object.assign(new Error('stopped'), { remedy: 'split the block', blockIndex: 3 }),
                )
              }, 15)
            })
          }),
      })
      const parsed = await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser,
        budget: { startUpMs: 40, perBlockMs: 0 },
      })
      const found = instrumentOf(parsed)
      expect(found[0]?.message).toMatch(/valid\/a\.md:10/)
      expect(found[0]?.suggestion).toBe('split the block')
    })

    it('reports an invalid verdict with an empty message as the instrument', async () => {
      const parser = stub({
        parse: (texts) =>
          texts.map((t): CodeBlockVerdict => {
            const v = judge(t)
            return v.outcome === 'invalid' ? { ...v, message: '' } : v
          }),
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      )
      expect(found[0]?.message).toMatch(/empty message/)
    })

    // Third round: the second review of PR #209.
    it('refuses an Array subclass whose copies report a length and yield no canary', async () => {
      class Hollow<T> extends Array<T> {}
      // `map`, `slice` and spread on a Hollow build through this, which reports a length and holds nothing.
      Object.defineProperty(Hollow, Symbol.species, {
        // The shape the defect had: an object that reports one entry and yields none.
        get: () =>
          class {
            length = 1;
            *entries(): Generator<[number, unknown]> {
              // yields nothing
            }
          },
      })
      const canaries = new Hollow<{ text: string; expect: 'invalid' }>()
      canaries.push({ text: '%%canary-invalid', expect: 'invalid' })
      // Accepts every block, so only a checked canary can catch it.
      const parser = stub({ canaries, parse: (texts) => texts.map(() => ({ outcome: 'valid' })) })
      const parsed = await parseCodeBlocks(at('broken'), { language: 'mermaid', parser })
      expect(instrumentOf(parsed)[0]?.message).toMatch(/canary 1 was answered wrongly/)
    })

    it('reports a verdict whose getter throws as the instrument, naming the text', async () => {
      const parser = stub({
        parse: (texts) =>
          texts.map((t, i) => {
            if (i !== 3) return judge(t)
            return {
              get outcome(): string {
                throw new Error('getter exploded')
              },
            }
          }),
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      )
      expect(found[0]?.message).toMatch(/text 4 could not be read \(getter exploded\)/)
    })

    it('reports a line that is not a whole number as the instrument', async () => {
      const parser = stub({
        parse: (texts) =>
          texts.map((t) => {
            const v = judge(t)
            return v.outcome === 'invalid' && !t.startsWith('%%') ? { ...v, line: 2.5 } : v
          }),
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('broken'), { language: 'mermaid', parser }),
      )
      expect(found[0]?.message).toMatch(/neither a whole number nor null/)
    })

    it('reports a message of only spaces as empty', async () => {
      const parser = stub({
        parse: (texts) =>
          texts.map((t): CodeBlockVerdict => {
            const v = judge(t)
            return v.outcome === 'invalid' ? { ...v, message: '   ' } : v
          }),
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      )
      expect(found[0]?.message).toMatch(/empty message/)
    })

    it('names the canary a structured failure points at', async () => {
      const parser = stub({
        parse: () => {
          throw Object.assign(new Error('worker exited'), { remedy: 'reinstall', blockIndex: 1 })
        },
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), { language: 'mermaid', parser }),
      )
      expect(found[0]?.message).toMatch(/while parsing canary 2/)
    })

    it("names the caller's budget in an overrun", async () => {
      const parser = stub({
        parse: (texts) => {
          const until = Date.now() + 30
          while (Date.now() < until) {
            // overrun
          }
          return texts.map(judge)
        },
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), {
          language: 'mermaid',
          parser,
          budget: { startUpMs: 5, perBlockMs: 0 },
        }),
      )
      expect(found[0]?.message).toMatch(/from the caller's budget/)
    })

    it('freezes each verdict and the failure, so neither can be edited into a pass', async () => {
      const broken = await parseCodeBlocks(at('broken'), { language: 'mermaid', parser: stub() })
      const verdicts = broken.blocks.map((b) => b.verdict)
      expect(verdicts.every((v) => v !== null && Object.isFrozen(v))).toBe(true)
      const failed = await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser: stub({
          parse: () => {
            throw new Error('boom')
          },
        }),
      })
      expect(failed.failure !== null && Object.isFrozen(failed.failure)).toBe(true)
    })

    it('reports a rejection that arrives after the grace window without naming a block', async () => {
      const parser = stub({
        parse: (_texts, { signal }) =>
          new Promise<readonly CodeBlockVerdict[]>((_resolve, reject) => {
            signal.addEventListener('abort', () => {
              setTimeout(() => {
                reject(Object.assign(new Error('late'), { remedy: 'too late', blockIndex: 3 }))
              }, 200)
            })
          }),
      })
      const found = instrumentOf(
        await parseCodeBlocks(at('valid'), {
          language: 'mermaid',
          parser,
          budget: { startUpMs: 20, perBlockMs: 0 },
        }),
      )
      expect(found[0]?.message).toMatch(/ran past its budget/)
      expect(found[0]?.message).not.toMatch(/at the block/)
      expect(found[0]?.suggestion).not.toBe('too late')
    })

    // Fourth round: the third review of PR #209.
    it('refuses a canary list whose read throws, naming the parser', async () => {
      const parser = stub()
      Object.defineProperty(parser, 'canaries', {
        value: new Proxy([], {
          get: (target, key) => {
            if (key === 'length') throw new Error('length exploded')
            const value: unknown = Reflect.get(target, key)
            return value
          },
        }),
      })
      await expect(parseCodeBlocks(at('valid'), { language: 'mermaid', parser })).rejects.toSatisfy(
        configError(/canaries of stub@1\.0\.0 could not be read: length exploded/),
      )
    })

    it('caps a budget past the longest timer and hands the parser the cap', async () => {
      let seen = -1
      const parser = stub({
        parse: (texts, { budgetMs }) => {
          seen = budgetMs
          return texts.map(judge)
        },
      })
      await parseCodeBlocks(at('valid'), {
        language: 'mermaid',
        parser,
        budget: { startUpMs: 2_147_483_647, perBlockMs: 1 },
      })
      expect(seen).toBe(2_147_483_647)
    })

    // A synchronous parser's overrun is measured with `performance.now()`. A fake clock reaches the
    // default budget, and the cap, without waiting for either.
    const overrunBy = (ms: number): CodeBlockParser =>
      stub({
        parse: (texts) => {
          vi.advanceTimersByTime(ms)
          return texts.map(judge)
        },
      })
    const withFakeClock = async <T>(run: () => Promise<T>): Promise<T> => {
      vi.useFakeTimers({ toFake: ['performance', 'Date'] })
      try {
        return await run()
      } finally {
        vi.useRealTimers()
      }
    }

    it('names the defaults when the caller set no part of the budget', async () => {
      for (const budget of [undefined, {}]) {
        const parsed = await withFakeClock(() =>
          parseCodeBlocks(at('valid'), {
            language: 'mermaid',
            parser: overrunBy(20_000),
            ...(budget !== undefined && { budget }),
          }),
        )
        expect(instrumentOf(parsed)[0]?.message).toMatch(/11000 ms .*from the defaults\)/)
      }
    })

    it("names the caller's budget when the caller set only one part of it", async () => {
      const parsed = await withFakeClock(() =>
        parseCodeBlocks(at('valid'), {
          language: 'mermaid',
          parser: overrunBy(20_000),
          budget: { perBlockMs: 1 },
        }),
      )
      expect(instrumentOf(parsed)[0]?.message).toMatch(/from the caller's budget\)/)
    })

    it('says a budget past the longest timer was capped', async () => {
      const parsed = await withFakeClock(() =>
        parseCodeBlocks(at('valid'), {
          language: 'mermaid',
          parser: overrunBy(2 ** 31 + 1000),
          budget: { startUpMs: 2_147_483_647, perBlockMs: 1 },
        }),
      )
      expect(instrumentOf(parsed)[0]?.message).toMatch(
        /capped from 2147483651 ms at the longest a timer holds/,
      )
    })
  })
})
