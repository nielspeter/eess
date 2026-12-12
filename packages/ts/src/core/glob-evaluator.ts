// eess-exclude-start eess/no-dead-modules: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only importer it can see
// eess-exclude-end
import type { GlobSite } from '@nielspeter/eess'
import type { PathUniverse } from './path-universe.js'
import { nativeTsBoolean } from '../native-call.js'

/**
 * Whether a positive glob site matches nothing in any view of the project's paths a glob of its
 * kind is read in (a syntactic fault counts as dead): the engine's answer (`glob_eval::is_dead_site`,
 * finding 5209).
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function isDeadSite(site: GlobSite, universe: PathUniverse): boolean {
  return nativeTsBoolean('isDeadSite', [site, universe])
}
