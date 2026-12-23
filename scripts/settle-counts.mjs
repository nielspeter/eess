#!/usr/bin/env node
/**
 * settle-counts — settles the one kind of merge conflict a branch has with the change that took the
 * hand-written counts out, and nothing else.
 *
 * Three numbers were written by hand and edited by every branch: the bug board's counts line
 * (`work/bugs/BUGS.md`), the sabotage matrix's `FLOOR` (`native/crates/eess-py-native/tests/sabotage.py`)
 * and the builder test's counts (`packages/py/tests/test_builder.py`). They are derived now, so a
 * branch that still edits one of those lines conflicts with the branch that does not hold them, and
 * the answer is always the same: the line is not written any more. Run this in the middle of that
 * merge:
 *
 *     git merge origin/eess-py        # stops on the conflicts
 *     node scripts/settle-counts.mjs  # settles the count lines, lists what is left
 *
 * For each of the three files that is unmerged, it reads the three versions git keeps (the merge
 * base, and the two sides), finds the side that still writes the count, puts the base's own line
 * back on that side (which undoes only that side's edit of the count), and merges again with
 * `git merge-file`. Where that merge is clean the file is written and staged. Where it is not, the
 * file is written with the conflicts that are left, which are not about a count, and is not staged:
 * those are a person's to settle. It refuses, and changes nothing, where it cannot tell: a file
 * that is not one of the three, a side that writes the count line more than once or not at all, or
 * a merge in which neither side has taken the counts out.
 *
 * The bug board's rows are settled too, since they are no longer committed: where the other side
 * changed nothing in `BUGS.md` but rows and the counts line, its rows are dropped, and each record
 * they were of is asked for the `State`, `Severity` and `Origin` lines the board is written from.
 *
 * Exit 0: every unmerged file was one of the three and is settled. Exit 1: something is left.
 *
 * It has no test and is not meant to stay: it is used once by each branch that was open when the
 * counts went, and is deleted when the last of them has merged.
 */
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { lacking } from './lib/bug-status.mjs'

/**
 * `count`: the lines that were written by hand. `derived`: true of a version that no longer
 * writes them.
 */
const FILES = [
  {
    path: 'work/bugs/BUGS.md',
    count: [/^\*\*Updated:\*\* .*\*\*Open:\*\* .*$/],
    derived: (text) => !/^\*\*Updated:\*\* .*\*\*Open:\*\* /m.test(text),
    rows: /^\| ~?~?\[\d{4}/m,
  },
  {
    path: 'native/crates/eess-py-native/tests/sabotage.py',
    count: [/^FLOOR = \d+$/],
    derived: (text) => /^RETIRED\b/m.test(text),
  },
  {
    path: 'packages/py/tests/test_builder.py',
    count: [
      /^ {4}assert written == \d+$/,
      /^ {4}assert len\(\[n for n in no_terminal if selections\[n\]\]\) == \d+ and len\(no_terminal\) == \d+, len\(no_terminal\)$/,
    ],
    derived: (text) => !/^ {4}assert written == \d+$/m.test(text),
  },
]

function git(args, options = {}) {
  const r = spawnSync('git', args, { encoding: 'utf8', maxBuffer: 1 << 28, ...options })
  return { code: r.status, out: r.stdout ?? '', err: r.stderr ?? '' }
}

const top = git(['rev-parse', '--show-toplevel'])
if (top.code !== 0) {
  console.error('settle-counts: not in a git work tree')
  process.exit(1)
}
const root = top.out.trim()

/** The unmerged paths, each with the stages git holds for it (1 the base, 2 ours, 3 theirs). */
function unmerged() {
  const paths = new Map()
  for (const entry of git(['ls-files', '-u', '-z'], { cwd: root }).out.split('\0')) {
    const m = /^\d+ [0-9a-f]+ ([123])\t(.*)$/s.exec(entry)
    if (m === null) continue
    paths.set(m[2], [...(paths.get(m[2]) ?? []), m[1]])
  }
  return paths
}

/**
 * `side` with each count line put back as `base` writes it, or why that cannot be done. Only a
 * line the pattern matches is changed, and only to the base's own line.
 */
function countUndone(side, base, patterns) {
  let lines = side.split('\n')
  for (const pattern of patterns) {
    const inBase = base.split('\n').filter((l) => pattern.test(l))
    const at = lines.flatMap((l, i) => (pattern.test(l) ? [i] : []))
    if (inBase.length !== 1)
      return { why: `the merge base writes ${pattern} ${inBase.length} times` }
    if (at.length !== 1)
      return { why: `the side that writes the count writes ${pattern} ${at.length} times` }
    lines = lines.with(at[0], inBase[0])
  }
  return { text: lines.join('\n') }
}

/** The lines of `side` that `base` does not hold, and those of `base` that `side` does not. */
function changed(base, side) {
  const [before, after] = [new Set(base.split('\n')), new Set(side.split('\n'))]
  return [...after].filter((l) => !before.has(l)).concat([...before].filter((l) => !after.has(l)))
}

/**
 * The bug board's rows are not committed any more (`scripts/bugs-board.mjs` writes the board from the
 * records). Where one side has taken the rows out and the other changed nothing in the file but rows
 * and the counts line, the file is the first side's, and each record whose row is dropped is asked for
 * the lines the board reads. `undefined` where this is not that merge.
 */
/** A line of the board's table: a row of a record, its header, or its rule. Not a row of the page's other tables. */
const BOARD_LINE = /^\| (?:~~)?\[\d{4}|^\| ID +\||^\| -+ \| -+ \| -+ \| -+ \| -+ \|/

function rowsDropped(file, base, ours, theirs) {
  const gone = [ours, theirs].map((text) => !file.rows.test(text))
  if (gone[0] === gone[1]) return undefined
  const [kept, other] = gone[0] ? [ours, theirs] : [theirs, ours]
  const edits = changed(base, other)
  const beside = edits.filter(
    (l) => l !== '' && !BOARD_LINE.test(l) && !file.count.some((c) => c.test(l)),
  )
  if (beside.length > 0)
    return {
      left: `the side that still writes rows changed ${beside.length} line(s) that are no row: "${beside[0].slice(0, 60)}…"`,
    }
  writeFileSync(join(root, file.path), kept)
  const added = git(['add', '--', file.path], { cwd: root })
  if (added.code !== 0) return { left: `git add failed: ${added.err.trim()}` }
  // The records the dropped rows were of, as the work tree holds them now.
  const numbers = new Set(
    other
      .split('\n')
      .filter((l) => !base.split('\n').includes(l))
      .flatMap((l) => /^\| ~?~?\[(\d{4})/.exec(l)?.[1] ?? []),
  )
  const lacks = []
  const names = git(['ls-files', '--', 'work/bugs'], { cwd: root }).out.split('\n')
  for (const number of [...numbers].sort()) {
    const path = names.find((n) => new RegExp(`/${number}-[^/]*\\.md$`).test(n))
    if (path === undefined)
      lacks.push(`${number}: its row is dropped and no record of that number is in work/bugs/`)
    else {
      const none = lacking(readFileSync(join(root, path), 'utf8'))
      if (none.length > 0)
        lacks.push(`${path}: no ${none.join(', ')} line under ## Status (its row is dropped)`)
    }
  }
  return lacks.length === 0
    ? {
        settled: true,
        note: `${numbers.size} row(s) of this branch dropped, each record with its State, Severity and Origin`,
      }
    : { left: `the rows are dropped and the file staged, but: ${lacks.join('; ')}` }
}

function settle(file, stages) {
  if (stages.join('') !== '123')
    return {
      left: `it is not changed on both sides (stages ${stages.join(', ')}): added or deleted on one`,
    }
  const [base, ours, theirs] = [1, 2, 3].map(
    (n) => git(['show', `:${n}:${file.path}`], { cwd: root }).out,
  )
  if (file.rows !== undefined) {
    const dropped = rowsDropped(file, base, ours, theirs)
    if (dropped !== undefined) return dropped
  }
  const derived = [file.derived(ours), file.derived(theirs)]
  if (!derived[0] && !derived[1])
    return {
      left: 'neither side has taken the counts out: merge the branch that did (origin/eess-py) first',
    }
  let [mine, yours] = [ours, theirs]
  if (!derived[0]) {
    const undone = countUndone(ours, base, file.count)
    if (undone.text === undefined) return { left: undone.why }
    mine = undone.text
  }
  if (!derived[1]) {
    const undone = countUndone(theirs, base, file.count)
    if (undone.text === undefined) return { left: undone.why }
    yours = undone.text
  }
  const dir = mkdtempSync(join(tmpdir(), 'settle-counts-'))
  try {
    const at = (name, text) => {
      writeFileSync(join(dir, name), text)
      return join(dir, name)
    }
    const merged = git([
      'merge-file',
      '-p',
      ...['-L', 'ours', '-L', 'base', '-L', 'theirs'],
      at('ours', mine),
      at('base', base),
      at('theirs', yours),
    ])
    if (merged.code < 0 || merged.code > 127)
      return { left: `git merge-file failed: ${merged.err.trim()}` }
    writeFileSync(join(root, file.path), merged.out)
    if (merged.code === 0) {
      const added = git(['add', '--', file.path], { cwd: root })
      return added.code === 0 ? { settled: true } : { left: `git add failed: ${added.err.trim()}` }
    }
    return {
      left: `the count is settled; ${merged.code} conflict${merged.code === 1 ? ' that is' : 's that are'} not a count ${merged.code === 1 ? 'is' : 'are'} left in the file, not staged`,
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

const paths = unmerged()
if (paths.size === 0) {
  console.error(
    'settle-counts: no unmerged file; nothing to settle (run it in the middle of a merge)',
  )
  process.exit(0)
}
let left = 0
for (const [path, stages] of paths) {
  const file = FILES.find((f) => f.path === path)
  if (file === undefined) {
    console.error(`  left     ${path}: not a file of counts; a person settles it`)
    left += 1
    continue
  }
  const result = settle(file, stages)
  if (result.settled) console.error(`  settled  ${path}${result.note ? `: ${result.note}` : ''}`)
  else {
    console.error(`  left     ${path}: ${result.left}`)
    left += 1
  }
}
console.error(
  left === 0
    ? `settle-counts: OK — ${paths.size} of ${paths.size} unmerged files settled; now \`git commit --no-edit\``
    : `settle-counts: ${paths.size - left} of ${paths.size} unmerged files settled, ${left} left for a person`,
)
process.exit(left === 0 ? 0 : 1)
