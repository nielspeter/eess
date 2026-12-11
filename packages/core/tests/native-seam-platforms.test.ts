// Finding 6111: the platforms the release ships its library for are written in the binding package
// (`@nielspeter/eess-binding`'s `optionalDependencies`, which its loader reads) and, for the refusal
// written where that package did not load, in core's seam. The package is the source; this holds the
// seam's copy equal to it, so a platform added to one and not the other is red here.
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { BINDING_PLATFORMS } from '../src/native-seam.js'

const PREFIX = '@nielspeter/eess-binding-'

describe('the platforms the refusal names (finding 6111)', () => {
  it("are the binding package's optional dependencies, in their order", () => {
    const file = createRequire(import.meta.url).resolve('@nielspeter/eess-binding/package.json')
    const pkg: unknown = JSON.parse(readFileSync(file, 'utf8'))
    const optional =
      typeof pkg === 'object' && pkg !== null && 'optionalDependencies' in pkg
        ? pkg.optionalDependencies
        : undefined
    const names = typeof optional === 'object' && optional !== null ? Object.keys(optional) : []
    expect(names.length).toBeGreaterThan(0)
    expect(names.every((n) => n.startsWith(PREFIX))).toBe(true)
    expect(BINDING_PLATFORMS.map(([platform]) => platform)).toEqual(
      names.map((n) => n.slice(PREFIX.length)),
    )
  })
})
