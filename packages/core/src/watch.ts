import { existsSync, readdirSync, statSync } from 'node:fs'
import { watch, type FileChangeInfo } from 'node:fs/promises'
import path from 'node:path'
import { isArchRuleError } from './errors.js'
import { isLibraryRefusal, isRefusal } from './native-seam.js'
import { writeStderr } from './stderr.js'
import { isNullaryCallable } from './type-guards.js'

/**
 * Watch-mode scheduling and the watch loop, shared by every dialect CLI.
 *
 * **Why this is in the kernel.** It was copied, and the copies drifted. Measured
 * on 2026-08-31: `watchAndRerun` scored 98% between `eess-ts` and `eess-mermaid`,
 * `RunScheduler.schedule` 100%, `RunScheduler.executeRun` 98% — and the drift was
 * not cosmetic. Two fixes had landed on the ts copy alone:
 *
 * - `isArchRuleError` instead of `err instanceof ArchRuleError`. The structural
 *   check exists because a rule file does not load through the same module
 *   registry as the CLI loading it, so `instanceof` is FALSE for an error that is
 *   an `ArchRuleError` in every way that matters. With the `instanceof` form,
 *   `eess-mermaid --watch` printed an ordinary rule failure as an unexpected
 *   crash.
 * - `isNullaryCallable(w.return)` instead of a `typeof` test plus
 *   `w.return.call(w)`, which the copy's own comment noted yields `any`.
 *
 * Nothing here needs a project or a tokenizer, so this unification is not
 * waiting on either decision plan 0188 turns on — see that plan's inventory.
 *
 * Kernel-safe: node builtins and this package only.
 */
export interface WatchOptions {
  /** Directories to watch, recursively. */
  watchDirs: string[]
  /** Additional individual files to watch (e.g. rule files). */
  watchFiles: string[]
  /** Which filenames inside `watchDirs` count as a change. */
  watchedFileRe: RegExp
  /** Runs on a debounced change, and before any where `runFirst` asks for it. */
  onChangeDetected: () => Promise<void>
  /**
   * Make the first run here too, once every watcher is set, so that a change during it is run again
   * for as it is during any other run (bug 1177). A caller that has run already leaves it out; what
   * changed while it ran, no run sees.
   */
  runFirst?: boolean
  /** Debounce window in ms. Default: 250. */
  debounceMs?: number
}

const DEFAULT_DEBOUNCE_MS = 250

/** `fs.watch` reports this when a watcher is closed; it is not a fault. */
const ABORTED = 'The operation was aborted'

/**
 * Scheduling logic for watch mode — separate from the loop so it is testable
 * without a filesystem.
 *
 * Debounces rapid triggers. A trigger arriving mid-run is remembered and
 * replayed once the run finishes, so a save during a run is never dropped and
 * never starts a second concurrent run.
 */
export class RunScheduler {
  private debounceTimer: ReturnType<typeof setTimeout> | undefined
  private running = false
  private _pendingRerun = false
  private readonly debounceMs: number
  private readonly onRun: (trigger: string) => Promise<void>
  #runCount = 0

  constructor(onRun: (trigger: string) => Promise<void>, debounceMs = DEFAULT_DEBOUNCE_MS) {
    this.onRun = onRun
    this.debounceMs = debounceMs
  }

  /**
   * Completed runs.
   *
   * Hard-private with a getter: the counter is this class's own bookkeeping, and
   * a caller that could reassign it would make the number mean nothing.
   */
  get runCount(): number {
    return this.#runCount
  }

  get pendingRerun(): boolean {
    return this._pendingRerun
  }

  get isRunning(): boolean {
    return this.running
  }

  /**
   * The first run, which no change asked for: nothing is cleared and no change is named. One that
   * comes meanwhile is remembered, as in every run.
   */
  runFirst(): Promise<void> {
    return this.run('(first run)')
  }

  /** Debounce a change on `trigger`, coalescing bursts into a single re-run. */
  schedule(trigger: string): void {
    if (this.debounceTimer) clearTimeout(this.debounceTimer)
    this.debounceTimer = setTimeout(() => {
      if (this.running) {
        this._pendingRerun = true
        return
      }
      this.executeRun(trigger)
    }, this.debounceMs)
  }

  private executeRun(trigger: string): void {
    process.stdout.write('\x1B[2J\x1B[H') // clear screen, preserve scrollback
    process.stdout.write(`Change detected: ${trigger}\n\n`)
    void this.run(trigger)
  }

  private run(trigger: string): Promise<void> {
    this.running = true
    this._pendingRerun = false
    this.#runCount++
    return this.onRun(trigger)
      .catch((err: unknown) => {
        // A refusal is printed, or ends the watch where no edit cures it (finding 6112).
        if (watchRefused(err)) return
        // A rule failure is the expected outcome of a watch run — swallow it and
        // let the reporter's own output stand. Anything else is a real fault.
        if (!isArchRuleError(err) && err instanceof Error) {
          console.error(err.message)
        }
      })
      .finally(() => {
        this.running = false
        if (this._pendingRerun) {
          this.executeRun('(queued change)')
        } else {
          process.stdout.write('\nWatching for changes...\n')
        }
      })
  }
}

/**
 * A watch's run that the native engine refused (finding 6112); `false` for anything else, which the
 * caller handles as before. Where no library eess can use loaded, no edit to a watched file cures
 * it and every later run would be refused the same: the watch ends as `exitOnRefusal` ends a
 * command line's run, `Error: ` and its text on stderr, exit 1. Any other refusal is printed as a
 * watch prints a run's error, its message on stderr, and the watch goes on: an edit to the rule
 * file can cure it. A dialect that makes its first run itself, as each did before bug 1177, answers
 * through this in its own `catch`: before, that `catch` dropped the refusal and the watch looked green.
 */
export function watchRefused(error: unknown): boolean {
  if (!isRefusal(error)) return false
  if (isLibraryRefusal(error)) {
    writeStderr(`Error: ${error.message}`)
    process.exit(1)
  }
  console.error(error.message)
  return true
}

/**
 * Consume one watcher, scheduling on each qualifying event. What a watcher fails with is said after
 * `firstRun`, below what that run says, and not at all where the run ends the watch.
 */
function consume(
  watcher: AsyncIterable<FileChangeInfo<string>>,
  label: string,
  onEvent: (event: FileChangeInfo<string>) => void,
  firstRun: () => Promise<void>,
): void {
  void (async () => {
    try {
      for await (const event of watcher) onEvent(event)
    } catch (err: unknown) {
      await firstRun()
      if (err instanceof Error && err.message !== ABORTED) {
        console.error(`Watcher error on ${label}: ${err.message}`)
      }
    }
  })()
}

/** The folders under `root`, each by its path relative to it. */
function foldersUnder(root: string, under = ''): string[] {
  const found: string[] = []
  for (const entry of readdirSync(path.join(root, under), { withFileTypes: true })) {
    if (!entry.isDirectory()) continue
    const rel = path.join(under, entry.name)
    found.push(rel, ...foldersUnder(root, rel))
  }
  return found
}

/**
 * Whether an event of `name` under `root` is a folder that came or went (bug 0676): Node's
 * recursive watcher reports a folder moved or renamed into, out of or within the tree by the
 * folder's own name, which no file pattern matches, and on Linux it drops the events of the files
 * a moved-in folder brings. `folders` is what the watch knows to be folders, kept up to date here.
 */
function folderCameOrWent(root: string, name: string, folders: Set<string>): boolean {
  const at = path.join(root, name)
  if (existsSync(at) && statSync(at).isDirectory()) {
    folders.add(name)
    for (const rel of foldersUnder(at)) folders.add(path.join(name, rel))
    return true
  }
  if (!folders.has(name)) return false
  for (const known of [...folders]) {
    if (known === name || known.startsWith(name + path.sep)) folders.delete(known)
  }
  return true
}

/**
 * Watch for file changes and re-run the callback.
 *
 * Uses `fs.watch` with `recursive: true` (Node 24+). Debounces rapid events; a
 * change during a run is queued and executed after it completes. A folder moved
 * into, out of or within a watched directory is a change (bug 0676), and a
 * watched file is watched through its folder, so a save that renames a new file
 * over it (as many editors save) is seen, and every save after it.
 *
 * With `runFirst` the first run is made here, after the watchers are set, which they are as soon as
 * they are made. Until it ends, Ctrl-C ends the process itself, as it does without a watch: a run
 * that is one long call lets no handler in.
 */
export function watchAndRerun(options: WatchOptions): void {
  const {
    watchDirs,
    watchFiles,
    watchedFileRe,
    onChangeDetected,
    debounceMs = DEFAULT_DEBOUNCE_MS,
  } = options
  const scheduler = new RunScheduler(onChangeDetected, debounceMs)
  const watchers: Array<AsyncIterable<FileChangeInfo<string>>> = []
  let first = Promise.resolve()
  const firstRun = (): Promise<void> => first

  for (const dir of watchDirs) {
    const root = path.resolve(dir)
    const folders = new Set(existsSync(root) ? foldersUnder(root) : [])
    const watcher = watch(root, { recursive: true })
    watchers.push(watcher)
    const onEvent = (event: FileChangeInfo<string>): void => {
      const name = event.filename
      if (!name) return
      if (watchedFileRe.test(name) || folderCameOrWent(root, name, folders)) {
        scheduler.schedule(name)
      }
    }
    consume(watcher, dir, onEvent, firstRun)
  }

  for (const file of watchFiles) {
    const target = path.resolve(file)
    const watcher = watch(path.dirname(target))
    watchers.push(watcher)
    const onEvent = (event: FileChangeInfo<string>): void => {
      if (event.filename === path.basename(target)) scheduler.schedule(path.basename(file))
    }
    consume(watcher, file, onEvent, firstRun)
  }

  // Graceful shutdown — close all watchers on SIGINT.
  const closeOnInterrupt = (): void => {
    process.on('SIGINT', () => {
      for (const w of watchers) {
        if ('return' in w && isNullaryCallable(w.return)) {
          void w.return()
        }
      }
      process.exit(0)
    })
  }
  if (options.runFirst !== true) return closeOnInterrupt()
  first = scheduler.runFirst()
  void first.then(closeOnInterrupt)
}
