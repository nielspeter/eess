// Which eess tree every recorder reads, and its pin. One variable: EESS_ROOT, else the clone of
// eess main beside this repository (`eess-main/`, built as eess's own CI builds it). The old clone
// (`eess/`) is still usable by setting EESS_ROOT.
//
// A recording is the real eess's answer at a commit, so it is made from a clean tree only: a tree
// with uncommitted changes (git status not empty) is refused, with a message. What eess's own
// commands write to ignored paths (node_modules, dist) is not part of `git status`.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, realpathSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { isAbsolute, join, resolve } from 'node:path'

export const REPO = resolve(import.meta.dirname, '../..')
/**
 * The eess clone a runner reads: `arg`, else `EESS_ROOT`, else `native/eess-stock`, named by its real
 * path. The clone is usually a link (`native/README.md`, "Running the cases"); a path climbing out
 * of it, written relative to the link rather than to where a process's working directory really is,
 * would name another place, and an answer naming the real path would not match its token (finding
 * 6185). The Rust runners canonicalise it the same way (`replay/runs.rs`, `replay/decided.rs`).
 */
export function eessRoot(arg = process.env.EESS_ROOT) {
  const root = resolve(arg ?? resolve(REPO, 'native/eess-stock'))
  return existsSync(root) ? realpathSync(root) : root
}

export const EESS_ROOT = eessRoot()

/**
 * The runners' scratch folder, outside the repository, whose corpus gate (eess's `check:corpus`)
 * indexes every file in it (finding 6132); where it sits changes no answer (a path glob reads no
 * folder above the project, finding 6138): `EESS_NATIVE_SCRATCH`, else
 * `eess-native/<FNV-1a of the checkout's real path>` in `XDG_CACHE_HOME`, or `~/.cache`, or the
 * system's temporary folder, the folder the Rust runners stage in (`replay/scratch.rs`). Made, and
 * named by its real path.
 */
export function scratch() {
  let dir = process.env.EESS_NATIVE_SCRATCH
  if (dir === undefined) {
    let hash = 0xcbf29ce484222325n
    for (const byte of Buffer.from(realpathSync(REPO))) hash = ((hash ^ BigInt(byte)) * 0x100000001b3n) & 0xffffffffffffffffn
    const absolute = (p) => (p !== undefined && isAbsolute(p) ? p : undefined)
    const cache = absolute(process.env.XDG_CACHE_HOME) ?? (absolute(process.env.HOME) !== undefined ? join(process.env.HOME, '.cache') : tmpdir())
    dir = join(cache, 'eess-native', hash.toString(16).padStart(16, '0'))
  }
  mkdirSync(dir, { recursive: true })
  return realpathSync(dir)
}

/** `{ root, commit, clean: true }` of the tree, or a thrown refusal when it has uncommitted changes. */
export function eessPin(root = EESS_ROOT) {
  const git = (...args) => execFileSync('git', ['-C', root, ...args], { encoding: 'utf8', maxBuffer: 1 << 28 })
  const commit = git('rev-parse', 'HEAD').trim()
  const status = git('status', '--porcelain').split('\n').filter(Boolean)
  if (status.length > 0) {
    throw new Error(
      `refusing to record from ${root}: its working tree is not clean (${status.length} line(s) of git status, first: ${JSON.stringify(status[0])}). ` +
        'A recorded answer is the real eess at a pinned commit: record from a clean clone (EESS_ROOT, default eess-main/).',
    )
  }
  return { root, commit, clean: true }
}

/** The pin a suite file carries: the commit and that its tree was clean (the root is a local path, left out). */
export const suitePin = (pin) => ({ commit: pin.commit, clean: pin.clean })
