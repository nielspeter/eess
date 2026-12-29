import type { ArchProject } from './project.js'
import { nativeCalled, nativePassed, registerCacheReset } from '@nielspeter/eess/internal'
import { nativeTsCall } from '../native-call.js'
import type { PathUniverse } from '@nielspeter/eess'
import { nativeGlue } from './native-hooks.js' // prettier-ignore: one line, so eess's line numbers stay

/**
 * The MATERIALIZER — walking a real project's source files into `PathUniverse`.
 *
 * `PathUniverse` and `viewsFor` are the KERNEL's, and always were by intent: the
 * kernel's own docstring says only the materializer needs the dialect's project
 * type. Both were nonetheless declared here too, byte-identically, until the
 * duplication was measured — `viewsFor` at 100%. Re-exported so this module
 * kept here as a type re-export because this dialect's public `pathUniverse()`
 * returns it. `viewsFor` is NOT re-exported — ADR-011 clause 2 forbids a dialect
 * forwarding anything from `/internal`, and its one caller imports it directly.
 */
export type { PathUniverse }

let cache = new WeakMap<ArchProject, PathUniverse>()
// A caller may hold its project over a reset, so the project's identity does not end this (bug 1172).
registerCacheReset(() => {
  cache = new WeakMap<ArchProject, PathUniverse>()
})

/**
 * The project's path universe, computed once per project.
 *
 * Memoized on the project identity, so a rule file with fifty rules pays for
 * one traversal rather than fifty.
 */
export function pathUniverse(project: ArchProject): PathUniverse {
  return nativeCalled('pathUniverse', '@nielspeter/eess-ts', nativePassed([project]), () => {
    const cached = cache.get(project)
    if (cached) return cached

    const filePaths = nativeGlue('pathUniverse()').universePaths(project) // finding 4749: the engine's files
    // Each path named from the tsconfig's folder and from the repository root: the engine's (finding 5209).
    const universe = universeOf(nativeTsCall('pathUniverse', [filePaths, project.tsConfigPath]))
    cache.set(project, universe)
    return universe
  })
}

/** The directory containing the tsconfig, with forward slashes and no trailing separator. */
function universeOf(v: unknown): PathUniverse {
  const list = (k: string): string[] => {
    const f: unknown = typeof v === 'object' && v !== null ? Reflect.get(v, k) : undefined
    return Array.isArray(f) ? f.map(String) : []
  }
  return {
    filePaths: list('filePaths'),
    parentDirs: list('parentDirs'),
    tsconfigRelativeFilePaths: list('tsconfigRelativeFilePaths'),
    tsconfigRelativeParentDirs: list('tsconfigRelativeParentDirs'),
    repoRelativeFilePaths: list('repoRelativeFilePaths'),
    repoRelativeParentDirs: list('repoRelativeParentDirs'),
  }
}
