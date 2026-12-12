import { describe, it, expect, vi, afterEach } from 'vitest'
import { silent } from '@nielspeter/eess'

afterEach(() => {
  vi.restoreAllMocks()
})

describe('BUG-0001: .excluding() matches element, file, and message', () => {
  describe('silent exclusions suppress unused-exclusion warnings', () => {
    it('silent() helper creates correct SilentExclusion shape', () => {
      const s = silent(/\.d\.ts$/)
      expect(s.pattern).toEqual(/\.d\.ts$/)
    })
  })
})
