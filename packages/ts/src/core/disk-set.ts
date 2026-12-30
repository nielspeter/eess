import type { ArchProject } from './project.js'
import {
  nativeCalled,
  nativeAskRead,
  nativeBareAsk,
  nativeHandle,
  nativePassed,
} from '@nielspeter/eess/internal'
import { EESS_TS } from '../native-asker.js'
import { nativeTsCall } from '../native-call.js'

/**
 * What is on disk under a project's repository root, which a dead glob is told apart by: a glob
 * that names TypeScript the project did not load, a folder with none, or nothing at all (bugs 0359,
 * 0368; ADR-016). The walk and each answer are the engine's (`vacuity::DiskSet`, finding 5209): one
 * walk per project, which the engine holds by the number it gave the project's disk set and answers
 * every glob from, as eess-ts's own disk set did (finding 5323). The engine keeps the walk until the
 * disk set is collected (finding 5350): while the project, or a caller, holds it, as eess-ts's lived
 * in a `WeakMap` by its project; `clearNative()` keeps it, as `clearRegisteredCaches` kept eess-ts's.
 */
export type OnDisk = 'holds-typescript' | 'no-typescript' | 'absent' | 'not-determined'

export interface DiskSet {
  classify(glob: string): OnDisk
  matchesOnlyFiles?(glob: string): boolean
  readonly exhaustion?: WalkExhaustion
}

/** A walk that gave up: where it started, its budget, and what consumed it (ADR-016). */
interface WalkExhaustion {
  readonly root: string
  readonly budget: number
  readonly consumers: readonly WalkConsumer[]
}

interface WalkConsumer {
  readonly dir: string
  readonly entries: number
}

const cache = new WeakMap<ArchProject, DiskSet>()

/** Each disk set made here gives its walk back to the engine once it is collected. */
const walks = new FinalizationRegistry<number>((held) => {
  try {
    nativeBareAsk(nativeHandle(), EESS_TS, { op: 'release', diskSet: held })
  } catch (error) {
    void error // deliberate: the library is gone, and with it what it held
  }
})

/** The project's disk walked and held by the engine: the number it holds the walk by, and what gave up. */
function walked(tsconfig: string): { held: number; exhaustion: unknown } {
  const line = nativeAskRead(EESS_TS, 'diskSet()', { op: 'diskSet', tsconfig })
  return { held: Number(line['diskSet']), exhaustion: line['exhaustion'] }
}

/** One ask of the engine's disk set `held` of `tsconfig`. */
function asked(
  tsconfig: string,
  held: number,
  classify: readonly string[],
  onlyFiles: readonly string[],
): Record<string, unknown> {
  const v: unknown = nativeTsCall('diskSet', [tsconfig, classify, onlyFiles, held])
  return typeof v === 'object' && v !== null ? Object.fromEntries(Object.entries(v)) : {}
}

function onDisk(v: unknown): OnDisk {
  return v === 'holds-typescript' || v === 'no-typescript' || v === 'absent' ? v : 'not-determined'
}

function exhaustionOf(v: unknown): WalkExhaustion | undefined {
  if (typeof v !== 'object' || v === null) return undefined
  const consumers: unknown = Reflect.get(v, 'consumers')
  return {
    root: String(Reflect.get(v, 'root')),
    budget: Number(Reflect.get(v, 'budget')),
    consumers: (Array.isArray(consumers) ? consumers : []).map((c: unknown) => ({
      dir: String(typeof c === 'object' && c !== null ? Reflect.get(c, 'dir') : ''),
      entries: Number(typeof c === 'object' && c !== null ? Reflect.get(c, 'entries') : 0),
    })),
  }
}

/** The answer `kept` holds for `glob`, or `ask`'s, kept: each glob asked of the engine once. */
function keptAnswer<T>(kept: Map<string, T>, glob: string, ask: () => T): T {
  const known = kept.get(glob)
  if (known !== undefined) return known
  const found = ask()
  kept.set(glob, found)
  return found
}

/** The disk set of a project, each answer once per glob. */
export function diskSet(project: ArchProject): DiskSet {
  return nativeCalled('diskSet', '@nielspeter/eess-ts', nativePassed([project]), () => {
    const cached = cache.get(project)
    if (cached) return cached
    const tsconfig = project.tsConfigPath
    const classified = new Map<string, OnDisk>()
    const onlyFiles = new Map<string, boolean>()
    const walk = walked(tsconfig)
    const held = walk.held
    const exhaustion = exhaustionOf(walk.exhaustion)
    const built: DiskSet = {
      classify: (glob: string): OnDisk =>
        keptAnswer(classified, glob, () => {
          const answer = asked(tsconfig, held, [glob], [])['classify']
          return onDisk(Array.isArray(answer) ? answer[0] : undefined)
        }),
      matchesOnlyFiles: (glob: string): boolean =>
        keptAnswer(onlyFiles, glob, () => {
          const answer = asked(tsconfig, held, [], [glob])['matchesOnlyFiles']
          return Array.isArray(answer) && answer[0] === true
        }),
      ...(exhaustion === undefined ? {} : { exhaustion }),
    }
    walks.register(built, held)
    cache.set(project, built)
    return built
  })
}
