import { describe, expect, it, vi } from 'vitest'
import { finishPreset, isArchRuleError, mergeCollectResults } from '@nielspeter/eess'
import { corpus, links, type Corpus } from '../../src/index.js'
import { adrEnforcement } from '../../src/rules/adr.js'
import { tree } from '../helpers/tree.js'

// ADR-028 clause 7: where the whole run is seen, a waiver that any rule of its id spent is in use. A preset's rules are
// judged in the engine, so what their waivers waived reaches the run beside the preset's receipt, with the waiver that did
// it; without that, another rule of the id says here that the preset's waiver waives nothing.

const ID = 'adr/valid-tiers'
/** Its one row names a tier there is not, waived by the block around the table; the link under it goes nowhere. */
const RECORD = [
  '# 1',
  '',
  `<!-- eess-exclude-start ${ID}: the tier is not decided yet -->`,
  '',
  '## Enforcement',
  '',
  '| Clause | Tier | Mechanism | Status |',
  '| --- | --- | --- | --- |',
  '| **1** | 9 | review | manual |',
  '',
  '<!-- eess-exclude-end -->',
  '',
  '[gone](./gone.md)',
  '',
].join('\n')

/** A rule of the preset's id that is no rule of the preset's, with a finding of its own in the same record. */
const linksUnderTheSameId = (c: Corpus) =>
  links(c).that().areInternal().should().resolve().rule({ id: ID })

/** The lines of what `run` finds or throws, stderr left out. */
function lines(run: () => readonly { line: number }[]): number[] {
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
  try {
    return run().map((v) => v.line)
  } catch (err) {
    if (!isArchRuleError(err)) throw err
    return err.violations.map((v) => v.line)
  } finally {
    spy.mockRestore()
  }
}

describe('a waiver that a preset uses, and another rule of its id (ADR-028)', () => {
  const over = () => corpus({ cwd: tree({ 'adr/001.md': RECORD }), roots: ['**/*.md'] })

  it('CONTROL: the preset uses it, and finds nothing', () => {
    expect(lines(() => adrEnforcement(over(), { dir: 'adr/**', report: 'return' }))).toEqual([])
  })

  it('is in use where the two are finished together', () => {
    const c = over()
    const found = lines(() =>
      finishPreset(
        mergeCollectResults([
          linksUnderTheSameId(c).violations(),
          adrEnforcement(c, { dir: 'adr/**', report: 'return' }),
        ]),
      ),
    )
    // The broken link on line 13, and nothing of the comment on line 3.
    expect(found).toEqual([13])
  })

  it('CONTROL: alone, the other rule says of it that it waives nothing', () => {
    expect(lines(() => linksUnderTheSameId(over()).violations())).toEqual([13, 3])
  })
})
