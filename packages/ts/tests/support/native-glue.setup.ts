import { beforeAll } from 'vitest'

// The native host glue (finding 4749), loaded before any test runs, as each of the package's entry
// points loads it before anything of the package runs. Loaded in a hook, not at the top of this file:
// a test file's own `vi.mock`s are registered by then, so a module the glue's imports reach (here,
// `node:child_process`) is the one the test mocked, as it was before the glue moved out of `core`.
beforeAll(async () => {
  await import('../../src/native-glue.js')
})
