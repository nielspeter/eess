import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    include: ['tests/**/*.test.ts'],
    // Every request the tests send says which form of the answers its host reads (plan 1203).
    setupFiles: ['../core/tests/support/every-request.setup.ts'],
    globals: false,
    // ADR-024's source-text registry lives on `globalThis` and has no release, so each test file
    // gets its own realm state only while files are isolated.
    isolate: true,
  },
})
