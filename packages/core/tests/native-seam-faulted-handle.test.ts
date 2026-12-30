// Finding 6085: a handle that answered a fault refuses every later request (ADR-025 clause 15), so
// the host drops it and the next request makes a new one: one panic fails the rule it happened in,
// as a finding against the engine, and not every later rule of the process. The library is the real
// one, each of its handles wrapped so that one request can be made to fault as a panic does, after
// which that handle answers `earlier-panic` to everything, as the seam's own test of a planted panic
// measures it (eess-native's `crates/eess-seam/tests/seam/faulted.rs`).
import { afterEach, describe, expect, it, vi } from 'vitest'
import type * as NodeModule from 'node:module'

const planted = vi.hoisted(() => ({ faultNext: false, made: 0 }))

vi.mock('node:module', async (importOriginal) => {
  const actual = await importOriginal<typeof NodeModule>()
  const fault = (kind: string): string =>
    JSON.stringify({ fault: kind, detail: `a planted ${kind}` })
  // A method of the real handle, called on it: the library is JavaScript's to type, not this test's.
  const call = (o: object, name: string, args: unknown[]): unknown => {
    const f: unknown = Reflect.get(o, name)
    return typeof f === 'function' ? Reflect.apply(f, o, args) : undefined
  }
  const wrap = (real: unknown): unknown => {
    if (typeof real !== 'object' || real === null) return real
    const RealEngine: unknown = Reflect.get(real, 'Engine')
    if (typeof RealEngine !== 'function') return real
    const construct = (args: unknown[]): unknown => Reflect.construct(RealEngine, args)
    class Faulting {
      private readonly inner: object
      private faulted = false
      constructor(...args: unknown[]) {
        planted.made++
        const made = construct(args)
        this.inner = typeof made === 'object' && made !== null ? made : {}
      }
      private answer(asked: () => unknown): string {
        if (this.faulted) return fault('earlier-panic')
        if (planted.faultNext) {
          planted.faultNext = false
          this.faulted = true
          return fault('panic')
        }
        return String(asked())
      }
      judge(...args: unknown[]): string {
        return this.answer(() => call(this.inner, 'judge', args))
      }
      judgeWith(...args: unknown[]): string {
        return this.answer(() => call(this.inner, 'judgeWith', args))
      }
      judgeTexts(...args: unknown[]): string {
        return this.answer(() => call(this.inner, 'judgeTexts', args))
      }
      judgeTextsWith(...args: unknown[]): string {
        return this.answer(() => call(this.inner, 'judgeTextsWith', args))
      }
      clear(): void {
        call(this.inner, 'clear', [])
      }
    }
    return { ...real, Engine: Faulting }
  }
  return {
    ...actual,
    createRequire: (url: string | URL) => {
      const required = actual.createRequire(url)
      return Object.assign(
        (id: string): unknown =>
          id === '@nielspeter/eess-binding' ? wrap(required(id)) : required(id),
        required,
      )
    },
  }
})

const { currentHandle, bareAsk, KERNEL } = await import('../src/native-seam.js')
const { reportViolations } = await import('../src/report.js')
const { collectResult } = await import('../src/collect-result.js')

afterEach(() => {
  planted.faultNext = false
  vi.restoreAllMocks()
})

describe('a handle that faulted is dropped (finding 6085)', () => {
  it('the next request on the depth is judged on a new handle', () => {
    const before = currentHandle()
    planted.faultNext = true
    expect(bareAsk(before, KERNEL, { op: 'call', function: 'nothing', args: [] })['fault']).toBe(
      'panic',
    )
    const after = currentHandle()
    expect(after).not.toBe(before)
    expect(bareAsk(after, KERNEL, { op: 'call', function: 'nothing', args: [] })['fault']).toBe(
      undefined,
    )
  })

  it('the run reporting faults once, named, and the next report is made as before', () => {
    vi.spyOn(process.stderr, 'write').mockReturnValue(true)
    const receipt = () =>
      collectResult(
        [{ rule: 'r', ruleId: 'r/one', element: 'e', file: 'f.ts', line: 1, message: 'm' }],
        { examined: 1 },
      )
    const made = planted.made
    planted.faultNext = true
    expect(() => reportViolations(receipt())).toThrow(/eess-native faulted reporting .*\(panic\)/)
    const kept = reportViolations(receipt())
    expect(kept.map((v) => v.ruleId)).toEqual(['r/one'])
    expect(planted.made).toBeGreaterThan(made)
  })
})
