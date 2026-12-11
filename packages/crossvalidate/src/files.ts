import { nativeFiles } from './native/glue.js' // one line: eess's line numbers stay
import type { Selection, ElementInfo } from '@nielspeter/eess'

// Kernel re-exports (plan 0089 — standalone sufficiency): see mermaid-ts.ts.
export type { Selection, ElementInfo } from '@nielspeter/eess'

/**
 * A file matched by [[files]]. Its content is **not** read — this is a
 * path-selection brick. Callers that need the file's content (e.g. parse a
 * `package.json`) read `absPath` inside their own `identify`.
 */
export interface FileEntry {
  /** Repo-relative path, POSIX separators, e.g. `adr/001-toolchain.md`. */
  readonly path: string
  /** Absolute path — for callers that read content in `identify`. */
  readonly absPath: string
}

/** Options for [[files]]. */
export interface FilesOptions {
  /** Glob(s) selecting files, matched against repo-relative POSIX paths. */
  readonly glob: string | readonly string[]
  /** Root the globs resolve against. Defaults to `process.cwd()`. */
  readonly cwd?: string
  /** Globs excluded from the result (in addition to the built-in dir skips). */
  readonly ignore?: readonly string[]
  /** Display label for this side of a `correspondence()`. */
  readonly label: string
  /** Map a file to its correspondence identity (name/file/line). */
  readonly identify: (file: FileEntry) => ElementInfo
}

// Directories never walked — deps, build output, VCS. Mirrors the corpus walk.

/**
 * Turn a set of files into a `Selection` — the recurring "the code side is a
 * set of files" case (an ADR index binds to `adr/*.md`, a manifest binds to
 * `packages/*`). Feed the result to `correspondence()` as one side.
 *
 * Path selection only: the file's content is not read. When a file's identity
 * comes from its content (a `package.json`'s `name`), read `absPath` inside
 * `identify`. Results are sorted by path for deterministic output.
 *
 * ```ts
 * const adrFiles = files({
 *   glob: 'adr/*.md',
 *   label: 'ADR file',
 *   identify: (f) => ({ name: numberOf(f.path), file: f.path, line: 1 }),
 * })
 * ```
 */
export function files(opts: FilesOptions): Selection<FileEntry> {
  const said = nativeFiles([{ glob: opts.glob, cwd: opts.cwd, ignore: opts.ignore }])
  return {
    elements: said.elements,
    label: opts.label,
    identify: opts.identify,
    ...(said.sourceEmpty ? { sourceEmpty: true as const } : {}),
  }
}
