import { describe, it, expect, vi, afterEach } from 'vitest'
import { silent } from '@nielspeter/eess'

afterEach(() => {
  vi.restoreAllMocks()
})

describe('BUG-0001: .excluding() matches element, file, and message', () => {
  describe('silent exclusions declare that they may match nothing', () => {
    it('silent() keeps the pattern and the reason', () => {
      const s = silent(/\.d\.ts$/, 'one of the projects has none')
      expect(s.pattern).toEqual(/\.d\.ts$/)
      expect(s.reason).toBe('one of the projects has none')
    })
  })
})
