import { ArchConfigError } from '@nielspeter/eess'
import type { Project, SourceFile, CompilerOptions } from 'ts-morph'
import { tsMorphAnchorFor } from '../native-typescript.js'
import { adopterTsMorph } from '../native-readers.js'
import path from 'node:path'
import {
  nativeCalled,
  clearRegisteredCaches,
  nativeProbing,
  nativeProbeStop,
  nativeOutsideRecorded,
  nativePassed,
  nativeKernelDecided,
} from '@nielspeter/eess/internal'
import { nativeGlue } from './native-hooks.js'
import { member } from '../native-read.js'

/**
 * A loaded TypeScript project. Returned by `project()`.
 *
 * Its source files are the native engine's read of the project, each a ts-morph-shaped view
 * (ADR-025 clause 6, finding 4345); `_project` is a ts-morph `Project`, made when the
 * caller asks for it.
 * Use this as the first argument to entry points like `classes(p)`, `modules(p)`, etc.
 */
export interface ArchProject {
  /** Resolved absolute path to the tsconfig.json used to load this project. */
  readonly tsConfigPath: string

  /** Returns all source files included by the tsconfig. */
  getSourceFiles(): SourceFile[]

  /**
   * Resolved TypeScript compiler options (after `extends`), as `tsc` computes
   * them. Optional so bare `ArchProject` literals (test doubles) stay valid;
   * `project()` and `workspace()` always implement it. Used by `tsconfig()`.
   */
  getCompilerOptions?(): CompilerOptions

  /**
   * The underlying ts-morph Project.
   * @internal Used by entry points — not part of the public API.
   */
  readonly _project: Project
}

const cache = new Map<string, ArchProject>()

/**
 * A tsconfig path as its call is recorded: resolved in the folder the process stands in as the call
 * is made, so what the call made keeps that folder (bug 0971). What is no text is recorded as given:
 * the call's own body refuses it.
 */
function recordedPath(tsConfigPath: unknown): unknown {
  return typeof tsConfigPath === 'string' ? path.resolve(tsConfigPath) : tsConfigPath
}

/**
 * Load a TypeScript project from a tsconfig.json path.
 *
 * Returns a cached instance if the same tsconfig has been loaded before.
 * The tsconfig path is resolved to an absolute path before caching,
 * so relative and absolute paths pointing to the same file share one instance.
 *
 * @param tsConfigPath - Path to tsconfig.json (relative or absolute)
 * @throws {Error} If the tsconfig file does not exist
 */
export function project(tsConfigPath: string): ArchProject {
  // The call is recorded with the path resolved, as the project is kept (bug 0971): the engine reads
  // the project again from its recorded call, in the folder the process stands in by then.
  return nativeCalled(
    'project',
    '@nielspeter/eess-ts',
    nativePassed([recordedPath(tsConfigPath)]),
    () => {
      const resolved = path.resolve(tsConfigPath)

      const cached = cache.get(resolved)
      if (cached) {
        return cached
      }

      // Whether it exists, and the refusal, are the kernel's (finding 5956).
      nativeKernelDecided('tsconfigNotFound', ['project', [resolved]])

      // ADR-025 clause 6 (finding 4345): the native engine reads the project, and its files
      // are its views; a ts-morph project is made only for a caller who asks for one (`_project`) or for
      // an element of a file the engine builds no view of (finding 4923).
      let loaded: Project | undefined
      const tsMorph = (): Project => {
        if (nativeProbing()) throw nativeProbeStop('probing')
        if (loaded === undefined) {
          loaded = tsMorphProject(resolved)
          loadedFrom.set(loaded, [resolved])
        }
        return loaded
      }

      const archProject: ArchProject = {
        tsConfigPath: resolved,
        get _project() {
          return handedOut(archProject, tsMorph())
        },
        getSourceFiles() {
          return filesOf(archProject, loaded, { tsconfig: resolved })
        },
        getCompilerOptions() {
          return optionsOf(archProject, loaded, [resolved])
        },
      }

      cache.set(resolved, archProject)
      ownTsMorph.set(resolved, {
        make: tsMorph,
        made: () => (callerHeld.has(archProject) ? loaded : undefined),
      }) // finding 4675: the checker reads it without handing it out; bug 0725: only once the caller holds it
      return archProject
    },
  )
}

/**
 * A `project()`'s or `workspace()`'s files (finding 4345): each a view of the file the engine reads,
 * or, once the caller took its ts-morph project in hand (`_project`), that project's own, which the
 * caller may have changed.
 */
function filesOf(
  p: ArchProject,
  made: Project | undefined,
  read: { tsconfig: string } | { tsconfigs: string[] },
): SourceFile[] {
  return made !== undefined && callerHeld.has(p)
    ? made.getSourceFiles()
    : nativeGlue('getSourceFiles()').projectFiles(read)
}

/** A `project()`'s or `workspace()`'s compiler options: as TypeScript reads its tsconfig, or as the ts-morph project the caller holds has them. */
function optionsOf(
  p: ArchProject,
  made: Project | undefined,
  tsconfigs: readonly string[],
): CompilerOptions {
  return made !== undefined && callerHeld.has(p)
    ? made.getCompilerOptions()
    : nativeGlue('getCompilerOptions()').compilerOptions(tsconfigs)
}

/**
 * The ts-morph project `project()` holds for this tsconfig, made now if it has not been; `undefined`
 * when no `project()` names it: for an element of a file the engine builds no view of, which the
 * caller is handed as ts-morph's own node (finding 4923).
 */
export function tsMorphProjectOf(tsconfig: string): Project | undefined {
  return ownTsMorph.get(path.resolve(tsconfig))?.make() // not `_project`, which would hand the project out to the caller (`heldByCaller`)
}
const ownTsMorph = new Map<string, { make: () => Project; made: () => Project | undefined }>()

/**
 * A ts-morph project of `tsconfig`, for a caller who asked for one (`_project`) or for an element of
 * a file the engine builds no view of (finding 4923): made with the adopter's own ts-morph, since
 * eess-ts depends on none (bug 0725); refused by name where none resolves.
 */
function tsMorphProject(tsconfig: string): Project {
  // The ts-morph the project resolves, as its views' kinds and its checker's numbering do (bug 0734);
  // the working directory's where it resolves none.
  const anchor = tsMorphAnchorFor(tsconfig)
  const tsMorph = adopterTsMorph(anchor)
  const Made = member(tsMorph, 'Project')
  if (tsMorph !== undefined && typeof Made !== 'function')
    throw new ArchConfigError(
      'project',
      `the ts-morph that resolves from ${path.dirname(anchor)} exports no \`Project\`, so no ts-morph project of ${tsconfig} can be made. Fix: reinstall ts-morph`,
    )
  if (typeof Made !== 'function')
    throw new ArchConfigError(
      'project',
      `a ts-morph project of ${tsconfig} was asked for (\`_project\`, or a file the native engine builds no view of, ` +
        `whose nodes are ts-morph's own), and no ts-morph resolves from ${path.dirname(tsconfig)} or ${process.cwd()}: eess-ts makes it with the ` +
        // On a line of its own, which the command reports as the remedy (bug 1133).
        "ts-morph your project resolves.\nFix: add `ts-morph` to your project's devDependencies.",
    )
  const made: unknown = Reflect.construct(Made, [{ tsConfigFilePath: tsconfig }])
  if (!isTsMorphProject(made))
    throw new ArchConfigError(
      'project',
      `the ts-morph that resolves from ${path.dirname(anchor)} made no project of ${tsconfig}`,
    )
  return made
}

/** Whether `v` is a ts-morph `Project` (ADR-005: read by its members, no cast). */
function isTsMorphProject(v: unknown): v is Project {
  return (
    typeof member(v, 'getSourceFiles') === 'function' &&
    typeof member(v, 'getProgram') === 'function' &&
    typeof member(v, 'addSourceFilesFromTsConfig') === 'function'
  )
} // each project()'s own ts-morph project, by its resolved tsconfig; each workspace()'s, by its resolved tsconfigs (finding 4791)

/** The ts-morph project `workspace(tsconfigs)` holds, made now if it has not been; `undefined` when no `workspace()` names them (finding 4791). */
export function tsMorphWorkspaceOf(tsconfigs: readonly string[]): Project | undefined {
  return ownTsMorph.get(workspaceKey(tsconfigs))?.make()
}

/**
 * The ts-morph project `project()` holds for this tsconfig if the caller took it in hand (`_project`,
 * read outside a rule), never made here: the native view's type reads are answered from its program
 * where there is one, so a process holds one TypeScript program for a tsconfig, not two (finding
 * 4521), and from a program of the checker's own where there is none (finding 4345). A project
 * eess-ts made itself, for an element of a file the engine builds no view of (finding 4923), is not
 * shared (bug 0725): it is the adopter's ts-morph's, with that ts-morph's TypeScript and lib files,
 * and the same type read must not answer otherwise after such a file was met. A caller who holds
 * the ts-morph project reads the types of ts-morph's world, as its own nodes are ts-morph's.
 */
export function tsMorphProjectHeld(tsconfig: string): Project | undefined {
  return ownTsMorph.get(path.resolve(tsconfig))?.made()
}

/** The ts-morph project `workspace(tsconfigs)` holds if one was made, never made here (finding 4345). */
export function tsMorphWorkspaceHeld(tsconfigs: readonly string[]): Project | undefined {
  return ownTsMorph.get(workspaceKey(tsconfigs))?.made()
}

/** A workspace's key: its tsconfigs resolved, in codepoint order. */
function workspaceKey(tsconfigs: readonly string[]): string {
  return tsconfigs
    .map((p) => path.resolve(p))
    .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))
    .join('\0')
}

// ─── Workspace (multi-tsconfig) ─────────────────────────────────

/** Each `workspace()`'s ts-morph project, by itself: its tsconfigs, sorted (finding 5206). */
const workspaceOf = new WeakMap<object, readonly string[]>()

/** The tsconfigs of the `workspace()` whose ts-morph project `project` is; `undefined` for any other. */
export function workspaceTsconfigsOf(project: object): readonly string[] | undefined {
  // A ts-morph project `project()` or `workspace()` made (of the adopter's ts-morph, bug 0725: so told
  // by `loadedFrom`, not by `instanceof`).
  if (loadedFrom.has(project)) return workspaceOf.get(project)
  // A view's project (finding 4345): a workspace()'s stands for its tsconfigs, all of them.
  const viewed = nativeGlue('workspaceTsconfigsOf()').viewTsconfigs(project)
  return viewed?.workspace === true ? viewed.tsconfigs : undefined
}

/**
 * The tsconfigs each ts-morph project `project()` or `workspace()` made was loaded from: what the
 * engine reads a file's project root by (`rootOf`, finding 5209). A project the caller made has none.
 */
const loadedFrom = new WeakMap<object, readonly string[]>()

/** The tsconfigs `project` was loaded from by `project()` or `workspace()`; `undefined` for any other. */
export function loadedTsconfigsOf(project: object): readonly string[] | undefined {
  return loadedFrom.has(project)
    ? loadedFrom.get(project)
    : nativeGlue('loadedTsconfigsOf()').viewTsconfigs(project)?.tsconfigs
}

const workspaceCache = new Map<string, ArchProject>()

/**
 * Load multiple TypeScript projects into a unified view.
 *
 * Returns a standard `ArchProject` backed by a single ts-morph `Project`
 * that contains source files from all tsconfigs. This makes cross-workspace
 * imports visible to `beImported()`, `haveNoUnusedExports()`, and all other
 * conditions that traverse the import graph.
 *
 * Paths are sorted alphabetically before loading. The alphabetically first
 * tsconfig's compiler options are used for type checking — this makes
 * behavior deterministic regardless of the order paths are passed.
 * Subsequent tsconfigs only contribute their source files.
 *
 * @param tsConfigPaths - Paths to tsconfig.json files (relative or absolute)
 * @throws {Error} If any tsconfig file does not exist or if no paths are provided
 *
 * @example
 * const ws = workspace([
 *   'apps/web/tsconfig.json',
 *   'apps/api/tsconfig.json',
 *   'packages/shared/tsconfig.json',
 * ])
 *
 * modules(ws)
 *   .that().resideInFolder('** /packages/shared/src/** ')
 *   .should().satisfy(noUnusedExports())
 *   .check()
 */
export function workspace(tsConfigPaths: string[]): ArchProject {
  // Recorded with each path resolved, in the order given, as `project()`'s is (bug 0971).
  const recorded: unknown = Array.isArray(tsConfigPaths)
    ? tsConfigPaths.map(recordedPath)
    : tsConfigPaths
  return nativeCalled('workspace', '@nielspeter/eess-ts', nativePassed([recorded]), () => {
    if (tsConfigPaths.length === 0) {
      throw new ArchConfigError(
        'workspace',
        'workspace() requires at least one tsconfig path.\n' +
          'Example: workspace(["apps/web/tsconfig.json", "packages/shared/tsconfig.json"])',
      )
    }

    // Sort resolved paths so the primary config (first) is deterministic
    // regardless of call order. workspace([A,B]) and workspace([B,A]) produce
    // identical projects with the same compiler options (alphabetically first wins).
    // Unicode codepoint order — deterministic across all OS locales (no localeCompare)
    const resolvedPaths = tsConfigPaths
      .map((p) => path.resolve(p))
      .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))

    const cacheKey = resolvedPaths.join('\0')
    const cached = workspaceCache.get(cacheKey)
    if (cached) {
      return cached
    }

    // Validate all paths exist before creating the project: the kernel's check and refusal (finding 5956).
    nativeKernelDecided('tsconfigNotFound', ['workspace', resolvedPaths])

    // Create project with the alphabetically first tsconfig's compiler options
    const primaryConfig = resolvedPaths[0]
    if (!primaryConfig) throw new ArchConfigError('workspace', 'No resolved paths available')
    // ADR-025 clause 6: made only for a caller who asks for it, as in `project()`.
    let loaded: Project | undefined
    const tsMorph = (): Project => {
      if (nativeProbing()) throw nativeProbeStop('probing')
      if (loaded === undefined) {
        const made = tsMorphProject(primaryConfig)
        // Add source files from remaining tsconfigs
        for (let i = 1; i < resolvedPaths.length; i++) {
          const configPath = resolvedPaths[i]
          if (configPath) made.addSourceFilesFromTsConfig(configPath)
        }
        // EVERY config (bug 0035).
        loadedFrom.set(made, resolvedPaths)
        workspaceOf.set(made, resolvedPaths)
        loaded = made
      }
      return loaded
    }

    const archProject: ArchProject = {
      tsConfigPath: primaryConfig,
      get _project() {
        return handedOut(archProject, tsMorph())
      },
      getSourceFiles() {
        return filesOf(archProject, loaded, { tsconfigs: resolvedPaths })
      },
      getCompilerOptions() {
        return optionsOf(archProject, loaded, resolvedPaths)
      },
    }

    workspaceCache.set(cacheKey, archProject)
    ownTsMorph.set(cacheKey, {
      make: tsMorph,
      made: () => (callerHeld.has(archProject) ? loaded : undefined),
    }) // finding 4791: the checker reads it without handing it out; bug 0725: only once the caller holds it
    return archProject
  })
}

/**
 * Clear the project singleton cache.
 *
 * Used by watch mode to force fresh ts-morph Project creation on re-runs,
 * and by tests for isolation between test cases.
 *
 * Clears both the `project()` and `workspace()` caches.
 */
export function resetProjectCache(): void {
  return nativeCalled('resetProjectCache', '@nielspeter/eess-ts', [], () => {
    cache.clear()
    workspaceCache.clear()
    // Plan 0075/0076: the memoized element collections and module edges are keyed
    // on objects this function replaces, so `project()` callers are covered by
    // identity alone. A consumer holding their OWN `ArchProject` is not, and this
    // is their documented way to invalidate after mutating the ts-morph project.
    clearRegisteredCaches()
  })
}

/**
 * The projects whose ts-morph project the caller took in hand (`_project`, read outside eess): it
 * may have changed it since (`createSourceFile`), so the engine is sent what that project holds
 * (`heldPlan` in `native-collect.ts`) instead of reading its tsconfigs from the disk.
 */
const callerHeld = new WeakSet<object>()
function handedOut<T>(p: object, made: T): T {
  if (nativeOutsideRecorded()) callerHeld.add(p)
  return made
}
export function heldByCaller(p: object): boolean {
  return callerHeld.has(p)
}
