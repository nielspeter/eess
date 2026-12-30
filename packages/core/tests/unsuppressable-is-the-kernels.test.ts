import { describe, expect, it } from 'vitest'
import { DECLARE_INSTEAD, UNSUPPRESSABLE } from '../src/unsuppressable.js'
import { askRead, KERNEL } from '../src/native-seam.js'

// Finding 5291: the host keeps these two sentences as its own text (reading them from the kernel
// would load the library on `import`); the kernel has them too (`violation::UNSUPPRESSABLE`,
// `DECLARE_INSTEAD`) and writes them into the findings it makes. They must not drift apart.
describe("the host's unsuppressable sentences are the kernel's", () => {
  it.each([
    ['UNSUPPRESSABLE', UNSUPPRESSABLE],
    ['DECLARE_INSTEAD', DECLARE_INSTEAD],
  ])('%s', (name, text) => {
    expect(askRead(KERNEL, `${name}`, { op: 'call', function: name, args: [] })['value']).toBe(text)
  })
})
