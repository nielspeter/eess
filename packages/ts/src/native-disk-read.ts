import { lstatSync, readdirSync, readFileSync, realpathSync, statSync } from 'node:fs'
import type { BigIntStats, Dirent } from 'node:fs'
import { join } from 'node:path'
import { nativeAskRead } from '@nielspeter/eess/internal'
import { EESS } from './native-asker.js'
import { member } from './native-read.js'

/**
 * How a read asked of a path, in the kernel's words (`eess_kernel::derived`): about what it names,
 * links followed; about the path itself, a link not followed; for a folder's entries.
 */
type How = 'follow' | 'unfollowed' | 'listed'

/** `[seconds, nanoseconds]` since the epoch, the nanoseconds always forward, as `stat` gives them. */
type Time = readonly [seconds: number, nanoseconds: number]

/**
 * A path's stamp in the kernel's `derived` words (`eess_kernel::stamp::Stamp`): its kind, its length,
 * its times of modification and of change, and its inode and device as decimal texts, which a
 * JavaScript number does not hold exactly; `null` where nothing can be stat'd there.
 */
type Stamp = readonly [
  kind: 'file' | 'folder' | 'link' | 'other',
  length: number,
  modified: Time,
  changed: Time,
  inode: string,
  device: string,
]

const SECOND = 1_000_000_000n
const MILLISECONDS = 1000

function timeOf(ns: bigint): Time {
  const rest = ns % SECOND
  const nanos = rest < 0n ? rest + SECOND : rest
  return [Number((ns - nanos) / SECOND), Number(nanos)]
}

function kindOf(s: BigIntStats): Stamp[0] {
  if (s.isSymbolicLink()) return 'link'
  if (s.isDirectory()) return 'folder'
  return s.isFile() ? 'file' : 'other'
}

/** The stamp of `path` as the disk has it now; off Unix the last three hold nothing, as the kernel takes it there. */
function stampOf(path: string, how: How): Stamp | null {
  let s: BigIntStats | undefined
  try {
    s =
      how === 'unfollowed'
        ? lstatSync(path, { bigint: true, throwIfNoEntry: false })
        : statSync(path, { bigint: true, throwIfNoEntry: false })
  } catch (error) {
    void error // deliberate: what cannot be stat'd is nothing there, as the kernel's stamp has it
    return null
  }
  if (s === undefined) return null
  const unix = process.platform !== 'win32'
  return [
    kindOf(s),
    Number(s.size),
    timeOf(s.mtimeNs),
    unix ? timeOf(s.ctimeNs) : [0, 0],
    unix ? String(s.ino) : '0',
    unix ? String(s.dev) : '0',
  ]
}

/**
 * One read eess-ts's host makes of the disk itself, for TypeScript's program: every path it asks of
 * is stamped before it is read, an absent one too, so what was made of the read can be kept for as
 * long as each path is as it was (bug 1172). The kernel judges the stamps, by the family's one rule
 * for a read (`derived`, bug 0832): each against the disk as it is now, and none trusted that
 * changed less than two seconds before the read began, since a second change within a coarse
 * clock's grain would leave it as it was.
 *
 * A path is stamped once for each way it is asked, and what it is told to be is that stamp's.
 */
export class DiskRead {
  /** When it began, in seconds since the epoch. */
  private readonly at = Date.now() / MILLISECONDS
  private readonly seen = new Map<How, Map<string, Stamp | null>>()
  private bounded = true

  private saw(path: string, how: How): Stamp | null {
    let kept = this.seen.get(how)
    if (kept === undefined) this.seen.set(how, (kept = new Map<string, Stamp | null>()))
    const first = kept.get(path)
    if (first !== undefined) return first
    const stamp = stampOf(path, how)
    kept.set(path, stamp)
    return stamp
  }

  /** The read asked the disk something no stamp here holds: what was made of it is never kept. */
  unstamped(): void {
    this.bounded = false
  }

  /** Whether `path` is a file (a link followed). */
  isFile(path: string): boolean {
    return this.saw(path, 'follow')?.[0] === 'file'
  }

  /** Whether `path` is a folder (a link followed). */
  isFolder(path: string): boolean {
    return this.saw(path, 'follow')?.[0] === 'folder'
  }

  /** `path` with its links resolved, or `path` where it cannot be (as ts-morph's `realpathSync` answers). */
  realOf(path: string): string {
    this.saw(path, 'follow')
    try {
      return realpathSync(path)
    } catch (error) {
      void error // deliberate: a path that does not resolve stands for itself
      return path
    }
  }

  /** The text of `path` in `encoding`, `undefined` where the disk holds no such file. */
  textOf(path: string, encoding: BufferEncoding): string | undefined {
    return this.isFile(path) ? readFileSync(path, encoding) : undefined
  }

  /** A folder's files and folders by name, each link read as what it names (ts-morph's `readDirSync`). */
  entriesOf(dir: string): { files: string[]; directories: string[] } {
    this.saw(dir, 'listed')
    const files: string[] = []
    const directories: string[] = []
    let entries: Dirent[]
    try {
      entries = readdirSync(dir, { withFileTypes: true })
    } catch (error) {
      // A folder that is not there holds nothing, as ts-morph reads it; one it cannot read is thrown,
      // as ts-morph throws it, never read as empty.
      const code = member(error, 'code')
      if (code === 'ENOENT' || code === 'ENOTDIR') return { files, directories }
      throw error
    }
    for (const e of entries) {
      // A link's target may change while its folder's entries do not: it is stamped itself, and through.
      const linked = e.isSymbolicLink()
      if (linked) this.saw(join(dir, e.name), 'unfollowed')
      if (linked ? this.isFile(join(dir, e.name)) : e.isFile()) files.push(e.name)
      else if (linked ? this.isFolder(join(dir, e.name)) : e.isDirectory()) directories.push(e.name)
    }
    return { files, directories }
  }

  /** Whether every path it asked of is as it was, as the kernel judges the stamps; anything but its yes is no. */
  holds(): boolean {
    if (!this.bounded) return false
    const seen = [...this.seen].flatMap(([how, kept]) =>
      [...kept].map(([path, stamp]) => [path, how, stamp]),
    )
    try {
      const said = nativeAskRead(EESS, "a program's read", {
        op: 'derived',
        derived: { at: this.at, torn: false, seen },
      })
      return said['holds'] === true
    } catch (error) {
      void error // deliberate: an engine that does not answer vouches for nothing; what was made is made again
      return false
    }
  }
}
