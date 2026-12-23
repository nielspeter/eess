#!/usr/bin/env node
/**
 * bugs-board — the bug board, written from the records.
 *
 * The board's rows were written by hand in `work/bugs/BUGS.md`, one for each record, and every
 * branch that filed or closed a bug edited them: two branches that each added a row at one place
 * conflicted, whatever the rows said (bug 0988's measurement: the file conflicted in 44 of 55
 * pairs of open branches). A table that every branch must edit conflicts however it is made, so
 * the rows are not committed any more. Each record already says what its row said, in its title
 * and under `## Status` (`State`, `Severity`, `Origin`), and this writes the table from them.
 *
 *     npm run bugs                         # prints the board, and writes reports/bugs-board.md (git-ignored)
 *     node scripts/bugs-board.mjs --stdout # prints it only (CI: the `test` job's summary)
 *     node scripts/bugs-board.mjs --lacking <record.md> ...
 *                                          # which of State, Severity, Origin each record lacks; exit 1 if any
 *
 * The State is read with the ledger preset's own `findState` and the lane's own vocabulary
 * (`scripts/lib/ledger-lanes.mjs`), as `check:ledger` reads it, so the board cannot say another
 * state than the gate judges. A record that lacks a line gets `—` in its cell and is counted in the
 * summary line: nothing is guessed. It is a view and no gate: it exits 0 whatever the records say,
 * unless asked what they lack.
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { posix } from 'node:path'
import { corpus } from '@nielspeter/eess-md'
import { findState } from '@nielspeter/eess-md/rules/ledger'
import { lacking, statusLine } from './lib/bug-status.mjs'
import { LANES } from './lib/ledger-lanes.mjs'

const LANE = LANES.find((lane) => lane.name === 'bugs')
const FOLDER = 'work/bugs'
// Outside every corpus root (`work/`, `adr/`, `docs/`), in the folder `.gitignore` already keeps out of git:
// the gates read what is on disk, and a board beside the records was judged as one of them.
const OUT = 'reports'
const BOARD = `${OUT}/bugs-board.md`

/** `text`'s relative links, written from `from` (a folder), as they read from `to`. */
function relinked(text, from, to) {
  return text.replace(/\]\((\.{1,2}\/[^)\s]*)\)/g, (_, target) => {
    const [path, fragment] = target.split('#')
    const moved = posix.relative(to, posix.join(from, path)) || '.'
    return `](${moved.startsWith('.') ? moved : `./${moved}`}${fragment === undefined ? '' : `#${fragment}`})`
  })
}

/** A cell: one line, no bar that would end it. */
const cell = (text) =>
  text
    .replace(/\s+/g, ' ')
    .replace(/(?<!\\)\|/g, '\\|')
    .trim()

/** The first words of a Severity or Origin line: the grade, or who found it, without the reasons. */
const leading = (value) =>
  value === undefined || value === ''
    ? '—'
    : value
        .split(/ — | · |: |\. |; | \(/)[0]
        .replace(/\*\*|~~/g, '')
        .replace(/[:.]$/, '')

function records() {
  const out = []
  for (const doc of corpus({ roots: LANE.roots }).documents()) {
    const number = /(?:^|\/)(\d{4})-[^/]*\.md$/.exec(doc.relPath)?.[1]
    if (number === undefined) continue
    const folder = posix.dirname(doc.relPath)
    const heading = /^# (.*)$/m.exec(doc.text)?.[1] ?? ''
    // `# Bug 0123: title`, and the two records whose number is a link (`# [Bug 0703](…): title`).
    const title = heading.replace(/^\[?Bug \d{4}\]?(?:\([^)]*\))?[:\s—-]*\s*/, '')
    out.push({
      number,
      path: doc.relPath,
      title: relinked(title, folder, OUT),
      state: findState(doc.text, LANE.states, doc.root)?.state,
      severity: relinked(leading(statusLine(doc.text, 'Severity')), folder, OUT),
      origin: relinked(leading(statusLine(doc.text, 'Origin')), folder, OUT),
      lacking: lacking(doc.text),
    })
  }
  return out.sort((a, b) => b.number.localeCompare(a.number))
}

function table(rows) {
  const lines = ['| ID | Title | Severity | State | Origin |', '| --- | --- | --- | --- | --- |']
  for (const r of rows) {
    const link = `[${r.number}](${posix.relative(OUT, r.path)})`
    lines.push(
      `| ${link} | ${cell(r.title)} | ${cell(r.severity)} | ${r.state ?? '—'} | ${cell(r.origin)} |`,
    )
  }
  return lines.join('\n')
}

function board(all) {
  const open = all.filter((r) => r.state !== undefined && !LANE.terminalStates.includes(r.state))
  const unread = all.filter((r) => r.state === undefined)
  const counts = LANE.states
    .map((s) => `${all.filter((r) => r.state === s).length} ${s}`)
    .join(' · ')
  const parts = [
    '# Bug board',
    '',
    '<!-- Written by `npm run bugs` from the records under `work/bugs/`. Not committed: edit the record, not this file. -->',
    '',
    `${all.length} records: ${counts}${unread.length === 0 ? '' : ` · ${unread.length} with no State it reads`}.`,
    '',
    `## Open (${open.length})`,
    '',
    table(open),
  ]
  if (unread.length > 0)
    parts.push('', `## No State that is read (${unread.length})`, '', table(unread))
  for (const state of LANE.terminalStates) {
    const closed = all.filter((r) => r.state === state)
    parts.push('', `## ${state} (${closed.length})`, '', table(closed))
  }
  return `${parts.join('\n')}\n`
}

const args = process.argv.slice(2)
if (args[0] === '--lacking') {
  let wrong = 0
  for (const path of args.slice(1)) {
    const lacks = lacking(readFileSync(path, 'utf8'))
    if (lacks.length === 0) continue
    wrong += 1
    console.error(`  ${path}: no ${lacks.map((l) => `**${l}:**`).join(', ')} line under ## Status`)
  }
  console.error(
    wrong === 0
      ? `bugs-board: OK — ${args.length - 1} records, each with its State, Severity and Origin`
      : `bugs-board: ${wrong} of ${args.length - 1} records lack a line the board reads`,
  )
  process.exit(wrong === 0 ? 0 : 1)
}

const t0 = Date.now()
const all = records()
// On a page of GitHub's (the job summary) a link from this folder leads nowhere: there, each is written whole.
const { GITHUB_SERVER_URL, GITHUB_REPOSITORY, GITHUB_SHA } = process.env
const onGitHub =
  args.includes('--stdout') && GITHUB_REPOSITORY !== undefined && GITHUB_SHA !== undefined
const blob = `${GITHUB_SERVER_URL ?? 'https://github.com'}/${GITHUB_REPOSITORY}/blob/${GITHUB_SHA}/`
const text = onGitHub ? board(all).replaceAll('](../', `](${blob}`) : board(all)
if (!args.includes('--stdout')) {
  mkdirSync(OUT, { recursive: true })
  writeFileSync(BOARD, text)
}
process.stdout.write(text)
const without = (label) => all.filter((r) => r.lacking.includes(label)).length
console.error(
  `✓ bugs board — ${all.length} records under ${FOLDER}/ · ${without('Severity')} with no Severity line, ` +
    `${without('Origin')} with no Origin line` +
    `${args.includes('--stdout') ? '' : ` · written to ${BOARD}`} (${Date.now() - t0}ms)`,
)
