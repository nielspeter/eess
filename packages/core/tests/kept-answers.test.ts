// The kernel's one mechanism for kept answers (bug 0698): an answer asked again asks nothing; a miss
// asks a batch of the owner's units that doubles over a pass, ignores units with no questions, and
// stays near the units asked of for scattered questions; a unit the owner does not hold is not
// counted; an answer the engine did not vouch for is not kept; each hand-out is a copy of its own;
// `clearRegisteredCaches()` drops everything.
import { describe, expect, it } from 'vitest'
import { clearRegisteredCaches, NativeKeptAnswers, type NativeKeptRow } from '../src/internal.js'

/** Units `u0`…, each holding one question (`[unit]`) when `holds(i)`, and every batch asked. */
function world(n: number, holds: (i: number) => boolean = () => true) {
  const units = Array.from({ length: n }, (_, i) => `u${String(i)}`)
  const batches: string[][] = []
  const ask = (batch: readonly string[]): NativeKeptRow[] => {
    batches.push([...batch])
    return batch
      .filter((u) => holds(Number(u.slice(1))))
      .map((u) => ({ unit: u, key: [u], text: JSON.stringify({ of: u }) }))
  }
  return { units, batches, ask, all: () => units }
}

describe('KeptAnswers (bug 0698)', () => {
  it('a question asked again asks nothing, and each answer is a copy of its own', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    const w = world(4)
    const one = kept.answer(owner, { unit: 'u0', key: ['u0'] }, w.all, w.ask)
    expect(one).toEqual({ of: 'u0' })
    Reflect.set(Object(one), 'of', 'changed')
    expect(kept.answer(owner, { unit: 'u0', key: ['u0'] }, w.all, w.ask)).toEqual({ of: 'u0' })
    expect(w.batches).toEqual([['u0', 'u1']])
  })

  it('a pass in order doubles its batches', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    const w = world(64)
    for (const u of w.units)
      expect(kept.answer(owner, { unit: u, key: [u] }, w.all, w.ask)).toEqual({ of: u })
    expect(w.batches.map((b) => b.length)).toEqual([2, 4, 8, 16, 32, 2])
  })

  it('a pass in order doubles its batches however few units hold answers', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    const w = world(300, (i) => i % 10 === 0)
    for (const u of w.units.filter((_, i) => i % 10 === 0))
      kept.answer(owner, { unit: u, key: [u] }, w.all, w.ask)
    expect(w.batches.length).toBeLessThanOrEqual(8)
  })

  it('scattered questions ask for about as many units as they asked of', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    const w = world(1000)
    for (let i = 0; i < 1000; i += 100)
      kept.answer(owner, { unit: `u${String(i)}`, key: [`u${String(i)}`] }, w.all, w.ask)
    expect(w.batches.flat().length).toBeLessThanOrEqual(20)
  })

  it('a unit the owner does not hold is not asked, nor counted', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    const w = world(100)
    for (let i = 0; i < 50; i++)
      expect(
        kept.answer(owner, { unit: `x${String(i)}`, key: ['x'] }, w.all, w.ask),
      ).toBeUndefined()
    kept.answer(owner, { unit: 'u0', key: ['u0'] }, w.all, w.ask)
    expect(w.batches).toEqual([['u0', 'u1']])
  })

  it('an answer the engine did not vouch for is not kept, and its unit is not asked again', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    let asked = 0
    const ask = (batch: readonly string[]): NativeKeptRow[] => {
      asked += 1
      return batch.map((u) => ({ unit: u, key: [u] }))
    }
    const all = () => ['u0', 'u1']
    expect(kept.answer(owner, { unit: 'u0', key: ['u0'] }, all, ask)).toBeUndefined()
    expect(kept.answer(owner, { unit: 'u0', key: ['u0'] }, all, ask)).toBeUndefined()
    expect(asked).toBe(1)
  })

  it('clearRegisteredCaches() drops what is kept', () => {
    const kept = new NativeKeptAnswers()
    const owner = {}
    const w = world(2)
    kept.answer(owner, { unit: 'u0', key: ['u0'] }, w.all, w.ask)
    clearRegisteredCaches()
    kept.answer(owner, { unit: 'u0', key: ['u0'] }, w.all, w.ask)
    expect(w.batches).toHaveLength(2)
  })
})
