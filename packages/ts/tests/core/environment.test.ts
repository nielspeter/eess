import { createRequire } from 'node:module'
import { describe, it, expect, afterEach } from 'vitest'
import { detectFormat, isCI } from '@nielspeter/eess'

describe('detectFormat', () => {
  const originalEnv = { ...process.env }

  afterEach(() => {
    // Restore original env vars
    process.env['GITHUB_ACTIONS'] = originalEnv['GITHUB_ACTIONS']
    process.env['CI'] = originalEnv['CI']
    if (originalEnv['GITHUB_ACTIONS'] === undefined) {
      delete process.env['GITHUB_ACTIONS']
    }
    if (originalEnv['CI'] === undefined) {
      delete process.env['CI']
    }
  })

  it('returns "github" when GITHUB_ACTIONS=true', () => {
    process.env['GITHUB_ACTIONS'] = 'true'
    expect(detectFormat()).toBe('github')
  })

  it('returns "terminal" by default', () => {
    delete process.env['GITHUB_ACTIONS']
    expect(detectFormat()).toBe('terminal')
  })
})

describe('isCI', () => {
  const originalEnv = { ...process.env }

  afterEach(() => {
    process.env['GITHUB_ACTIONS'] = originalEnv['GITHUB_ACTIONS']
    process.env['CI'] = originalEnv['CI']
    if (originalEnv['GITHUB_ACTIONS'] === undefined) {
      delete process.env['GITHUB_ACTIONS']
    }
    if (originalEnv['CI'] === undefined) {
      delete process.env['CI']
    }
  })

  it('returns true when CI=true', () => {
    delete process.env['GITHUB_ACTIONS']
    process.env['CI'] = 'true'
    expect(isCI()).toBe(true)
  })
})

describe('what isCI and detectFormat send (bug 0704)', () => {
  /** Every request text the library's engines are handed while `run` runs. */
  function sentDuring(run: () => void): string[] {
    const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
    const engine: unknown = Reflect.get(Object(loaded), 'Engine')
    const proto: unknown = Reflect.get(Object(engine), 'prototype')
    const sent: string[] = []
    const methods = ['judge', 'judgeWith', 'judgeTexts', 'judgeTextsWith', 'judgeAsync']
    const kept = methods.map((m): [string, unknown] => [m, Reflect.get(Object(proto), m)])
    for (const [m, original] of kept) {
      if (typeof original !== 'function') continue
      Reflect.set(Object(proto), m, function (this: unknown, ...args: unknown[]): unknown {
        if (typeof args[0] === 'string') sent.push(args[0])
        const answer: unknown = Reflect.apply(original, this, args)
        return answer
      })
    }
    try {
      run()
    } finally {
      for (const [m, original] of kept) Reflect.set(Object(proto), m, original)
    }
    return sent
  }

  const UNREAD = 'EESS_TEST_UNREAD_0704'
  afterEach(() => {
    delete process.env[UNREAD]
    delete process.env['CI']
  })

  it('a variable the engine does not read is not sent, however large', () => {
    const large = 'x'.repeat(64 * 1024)
    process.env[UNREAD] = large
    for (const ask of [isCI, detectFormat]) {
      const sent = sentDuring(() => ask())
      expect(sent).toHaveLength(1)
      expect(sent[0]?.includes(large)).toBe(false)
    }
  })

  it('reads CI as each call is made', () => {
    delete process.env['GITHUB_ACTIONS']
    delete process.env['CI']
    expect(isCI()).toBe(false)
    process.env['CI'] = 'true'
    expect(isCI()).toBe(true)
  })
})
