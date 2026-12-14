import { describe, it, expect, afterEach } from 'vitest'
import { detectFormat, isCI } from '@nielspeter/eess'
import { sentDuring } from '../support/sent-to-engine.js'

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
  const UNREAD = 'EESS_TEST_UNREAD_0704'
  const before = { CI: process.env['CI'], GITHUB_ACTIONS: process.env['GITHUB_ACTIONS'] }
  afterEach(() => {
    delete process.env[UNREAD]
    for (const [name, value] of Object.entries(before)) {
      if (value === undefined) delete process.env[name]
      else process.env[name] = value
    }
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
