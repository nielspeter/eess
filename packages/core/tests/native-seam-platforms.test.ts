// Finding 6111: the platforms the release ships its library for are written in the binding package
// (`@nielspeter/eess-binding`'s `napi.targets`, from which the publish job writes the
// `optionalDependencies` its loader reads) and, for the refusal written where that package did not
// load, in core's seam. The package is the source; this holds the seam's copy equal to it, so a
// platform added to one and not the other is red here.
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { BINDING_PLATFORMS } from '../src/native-seam.js'

/** A Rust target as napi names its platform package: `x86_64-unknown-linux-gnu` is `linux-x64-gnu`. */
function platformOf(target: string): string {
  const [arch = '', , os = '', abi] = target.split('-')
  const cpu = arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'arm64' : arch
  return os === 'darwin' ? `darwin-${cpu}` : `${os}-${cpu}${abi === undefined ? '' : `-${abi}`}`
}

describe('the platforms the refusal names (finding 6111)', () => {
  it("are the binding package's napi targets, in their order", () => {
    // The package exports its loader only: its package.json is the one above `src/load.cjs`.
    const loader = createRequire(import.meta.url).resolve('@nielspeter/eess-binding')
    const file = join(dirname(loader), '..', 'package.json')
    const pkg: unknown = JSON.parse(readFileSync(file, 'utf8'))
    const napi = typeof pkg === 'object' && pkg !== null && 'napi' in pkg ? pkg.napi : undefined
    const targets =
      typeof napi === 'object' && napi !== null && 'targets' in napi && Array.isArray(napi.targets)
        ? napi.targets.filter((t): t is string => typeof t === 'string')
        : []
    expect(targets.length).toBeGreaterThan(0)
    expect(BINDING_PLATFORMS.map(([platform]) => platform)).toEqual(targets.map(platformOf))
  })
})
