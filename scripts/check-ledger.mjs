#!/usr/bin/env node
/**
 * Dogfood: eess's own honesty-at-close gate over this repo's plans corpus.
 *
 * The working method's first firm principle (see docs/working-method.md and the
 * kit under kit/): when a plan is finished, every part of it ends disposed —
 * done / done-otherwise / deferred→<home> / dropped-on-purpose — and the deferral
 * count is said out loud. A *done*-item (a terminal `State:` token, or a plan in
 * `completed/` / `wont-do/`) that still carries a silently-open `- [ ]` has lost
 * scope. This runs the `eess-md` `honestyAtClose` preset — the same gate the
 * portable kit ships — against our own corpus.
 *
 * Reports the denominator (done-items scanned) so a green is provably non-vacuous.
 * Exits non-zero on any finding. Run: `npm run check:ledger`.
 */
import { corpus } from '@nielspeter/eess-md'
import { findState, honestyAtClose, ledgerStats } from '@nielspeter/eess-md/rules/ledger'
import {
  collectResult,
  finishPreset,
  mergeCollectResults,
  reportViolations,
} from '@nielspeter/eess'
import { findUncoveredLanes, findLaneDoneVacuity, laneDirectories } from './lib/lane-coverage.mjs'
import { findFinishedNotClosed } from './lib/finished-not-closed.mjs'
import { laneClaims } from './lib/lane-claims.mjs'
import { LANES, UNLANED } from './lib/ledger-lanes.mjs'

// The lanes and their vocabularies live in `./lib/ledger-lanes.mjs`, shared with `check:corpus`.

const t0 = Date.now()
const elapsed = () => {
  const ms = Date.now() - t0
  return ms < 1000 ? `${ms}ms` : `${(ms / 1000).toFixed(2)}s`
}

// Per-lane scan. `report: 'return'` — the preset emits nothing and this script
// owns reporting (no double render, ADR-008 / plan 0070).
const scans = LANES.map((lane) => {
  const c = corpus({ roots: lane.roots })
  const opts = {
    doneFolders: lane.doneFolders,
    boardFiles: lane.boardFiles,
    states: lane.states,
    terminalStates: lane.terminalStates,
    closeInPlace: lane.closeInPlace,
    marks: lane.marks,
  }
  // The denominator comes from the preset, not from a copy of its logic here.
  // The previous version re-derived it with the pre-0119 region expression, so it
  // found a State line in 0 of 59 records while this section claimed to prove the
  // green non-vacuous. A denominator that can disagree with the gate is not one.
  const stats = ledgerStats(c, opts)
  const violations = honestyAtClose(c, { ...opts, report: 'return' })
  return { lane, stats, violations, byState: countByState(c, lane) }
})

/**
 * How many of a lane's records say each State, for the summary only: the board's counts, which were
 * written by hand in `work/bugs/BUGS.md` and edited by every branch that filed or closed a bug. Read
 * with the preset's own `findState`, as `findFinishedNotClosed` reads it, so this is no second
 * opinion of what a record says; a record with no State the vocabulary reads is counted under its
 * own heading, never dropped. No verdict depends on it.
 */
function countByState(c, lane) {
  const counts = new Map(lane.states.map((state) => [state, 0]))
  let unread = 0
  for (const doc of c.documents()) {
    if (lane.boardFiles.includes(doc.relPath.split('/').at(-1))) continue
    const state = findState(doc.text, lane.states, doc.root)?.state
    if (state === undefined) unread += 1
    else counts.set(state, (counts.get(state) ?? 0) + 1)
  }
  return {
    counts: [...counts],
    unread,
    total: [...counts.values()].reduce((a, b) => a + b, unread),
  }
}

// The reverse check (bug 0121): a `work/` subdirectory no LANES entry claims,
// but which carries State:-shaped records, is exactly the blindness that let
// `work/proposals/**` go unscanned for two full proposal-review rounds. A
// records-free directory (work/spikes/, today) is not a finding.
const claimedTopSegments = new Set(LANES.flatMap((l) => l.roots.map((r) => r.split('/')[1])))
const uncoveredLaneViolations = findUncoveredLanes('work', claimedTopSegments)
// Purely for the summary's denominator. The judgment (does a directory carry
// records) stays inside findUncoveredLanes; this only counts what's on disk,
// through the same shared enumeration both gates now use.
const workDirCount = laneDirectories('work').length

// Plan 0481: every document under work/ is claimed by exactly one selection, a lane or a declared
// unlaned folder, stated as two eess-md `notExist()` rules. Beside `findUncoveredLanes`, which
// judges folders by the records they hold; `scripts/lib/lane-claims.mjs` says what each catches.
const claims = laneClaims(LANES, UNLANED)

// This repo's own corpus has carried done-items in every lane with a real
// terminalStates vocabulary for its entire history — a lane reporting 0 is
// never a legitimate Day 0 here (unlike a fresh `kit/`-bootstrapped project,
// which is why `expectEmptyDone` exists per-lane rather than this being a
// blanket assumption, and why this check lives here, in this repo's own
// wiring, not inside `honestyAtClose` itself). Checked **per lane**, not
// summed across all of them: bug 0131's round-2 review sabotaged `isDoneItem`
// globally and found the sum the only signal that would have caught it, but
// round 3's review found the sum itself has a hole — a corruption scoped to
// ONE lane (a `doneFolders`/`terminalStates` typo, a selector break) stays
// completely invisible as long as some OTHER lane still has a nonzero count.
// `findLaneDoneVacuity` produces real `ArchViolation`s (not a side boolean),
// so it flows through `reportViolations` the same as every other finding —
// silence is not "nothing deferred," and it is not "nothing done" either.
const laneDoneVacuousViolations = findLaneDoneVacuity(
  scans.map((s) => ({
    name: s.lane.name,
    terminalStates: s.lane.terminalStates,
    doneItems: s.stats.doneItems,
    expectEmptyDone: s.lane.expectEmptyDone,
  })),
)

// The reverse of honesty-at-close. `honestyAtClose` proves a DONE item hides no
// open box; this proves an OPEN item is not secretly finished. The missing
// direction is where completed work sat: 0170 and 0171 were both fully ticked,
// zero open, "ready to close", and open since 2026-08-19 with this gate green
// over them the whole time.
const finishedNotClosed = findFinishedNotClosed(
  scans.map((s) => ({
    roots: s.lane.roots,
    doneFolders: s.lane.doneFolders,
    states: s.lane.states,
    terminalStates: s.lane.terminalStates,
    // The same declaration `honestyAtClose` reads (plan 0454), so the two directions agree.
    marks: s.lane.marks,
  })),
)
const finishedNotClosedViolations = finishedNotClosed.violations

// **One receipt, built once, used by BOTH exits** — the shape
// `scripts/check-corpus.mjs` has carried since plan 0235, arriving here because
// ADR-014's row asks for a break-the-loop fixture on this gate's DEFAULT path
// and there was nothing on that path to fire: this script hand-printed its
// verdict and reached no emitter at all.
//
// **Every member is the receipt its own check returned.** Nothing here supplies
// a denominator from outside, and that is the correction plan 0263's first
// attempt at this phase needed after review. That attempt stamped
// `ledgerStats(...).scanned` onto `honestyAtClose`'s findings and a disk count
// onto `findUncoveredLanes`'s. Measured on it: severing `honestyAtClose` — the
// preset this gate exists to run, over all 216 records — left the gate printing
// `✓ every done-item reconciled` at exit 0 while the receipt attested 216
// examined. Of the nine checks the two rewritten gates covered, one reddened
// when its own check died. `scripts/release-gate.mjs` states the rule that
// broke, in this repo's own words: a denominator sourced from anywhere but the
// rule attests a check that may not have run, which is worse than no
// denominator at all.
//
// So each member below carries the count the check itself reached its assertion
// over: `honestyAtClose` already returns a `CollectResult` (it ends in
// `finishPreset(mergeCollectResults([…]))`), and `findUncoveredLanes`,
// `findLaneDoneVacuity` and `findFinishedNotClosed` each report their own.
// `mergeCollectResults` is fail-closed per member, so a check that goes quiet is
// named rather than absorbed by the others.
const receipt = mergeCollectResults([
  // One member per lane, not one for all three: a corruption scoped to a single
  // lane is invisible in a sum as long as another lane still scans — bug 0131's
  // round-3 finding, applied to the evidence rather than to the done-count.
  ...scans.map((s) => s.violations),
  uncoveredLaneViolations,
  claims.unclaimed,
  claims.claimedTwice,
  laneDoneVacuousViolations,
  collectResult(finishedNotClosedViolations, { examined: finishedNotClosed.examined }),
])

const violations = [
  ...scans.flatMap((s) => s.violations),
  ...uncoveredLaneViolations,
  ...claims.unclaimed,
  ...claims.claimedTwice,
  ...laneDoneVacuousViolations,
  ...finishedNotClosedViolations,
]
const scanned = scans.reduce((n, s) => n + s.stats.scanned, 0)
const doneCount = scans.reduce((n, s) => n + s.stats.doneItems, 0)
const readable = scans.reduce((n, s) => n + s.stats.withReadableState, 0)

const fmtArg = process.argv.indexOf('--format')
const format = fmtArg >= 0 ? process.argv[fmtArg + 1] : undefined
if (format === 'json' || format === 'github') {
  // ADR-008: the machine-readable path emits, because that is what it is for.
  // The gate runs first, so an evidence-free member reaches the consumer as a
  // finding rather than as a silent zero. `reportViolations` escalates an
  // unsuppressable emitter finding to a throw, so the exit below is reached only
  // when there is nothing to escalate — caught here rather than left to surface
  // as a bare stack trace in a CI log.
  const emitted = finishPreset(receipt, { report: 'return' })
  try {
    reportViolations(emitted, { format })
  } catch {
    process.exit(1)
  }
  process.exit(emitted.length > 0 ? 1 : 0)
}

const repoRoot = process.cwd()
const relTo = (file) =>
  file.startsWith(repoRoot) ? file.slice(repoRoot.length).replace(/^[/\\]/, '') : file
const line = (label, detail) => console.error(`  ${label.padEnd(11)}${detail}`)

console.error('')
console.error('check:ledger · honesty at close')
for (const sc of scans) {
  // A lane with no terminalStates AND no done-folders can never have a done-item —
  // as of plan 0216 no lane here is that shape, so this branch is dead in this
  // repo and kept for the kit's copiers, who may still declare one.
  // isDoneItem reduces to `[].includes(x)`, always false — so its box-disposition
  // check is dead code by construction, not "nothing happens to be closed yet."
  // Say so at the one place a reader actually looks, not just in a source
  // comment: an unqualified "0 done" here would read exactly like the other two
  // lanes' 0, which can become nonzero on the next commit and this can't.
  const doneNote =
    sc.lane.terminalStates.length === 0
      ? 'no terminal state — box-disposition check never runs on this lane'
      : 'ledger-checked'
  line(
    sc.lane.name,
    `${sc.stats.scanned} scanned · ${sc.stats.withReadableState} with a readable State · ` +
      `${sc.stats.doneItems} done (${doneNote})`,
  )
}
for (const sc of scans) {
  const said = sc.byState.counts.map(([state, n]) => `${n} ${state}`).join(' · ')
  const unread = sc.byState.unread === 0 ? '' : ` · ${sc.byState.unread} with no State it reads`
  line('by State', `${sc.lane.name}: ${said}${unread}`)
  // The same documents the preset counted, or this line is another opinion of the lane than the gate's.
  if (sc.byState.total !== sc.stats.scanned) {
    console.error(
      `  ✗ by State counted ${sc.byState.total} ${sc.lane.name} and the preset scanned ${sc.stats.scanned}: the two read different documents`,
    )
    process.exit(1)
  }
}
line(
  'lanes',
  `${LANES.length} declared · ${workDirCount} work/ director${workDirCount === 1 ? 'y' : 'ies'} · ` +
    `${uncoveredLaneViolations.length} uncovered`,
)
line(
  'claims',
  `${claims.documents} documents under work/ · ${claims.selections} selections ` +
    `(${LANES.length} lanes + ${UNLANED.length} unlaned) · ${claims.unclaimed.length} unclaimed · ` +
    `${claims.claimedTwice.length} claimed twice`,
)

// The same receipt the machine-readable path used, so the two exits cannot
// disagree about what was examined. ADR-008: this script owns its reporting on
// the terminal path, so the gate runs under `report: 'return'` here.
const verdict = finishPreset(receipt, { report: 'return' })
// `verdict` carries every member's violations as well as the gate's own, so an
// `emitter/*` id arriving from INSIDE a member (honestyAtClose runs its own
// emitter) would be counted twice — once in `violations`, once here. Subtract
// what the gate already knows about rather than filtering the whole verdict.
const known = new Set(violations)
const emitterFindings = verdict.filter(
  (v) => !known.has(v) && typeof v.ruleId === 'string' && v.ruleId.startsWith('emitter/'),
)
// A per-check ✓ above a red verdict is the summary contradicting itself, which
// is the same argument this file already applies to the count below. When
// evidence is missing, no line may claim its check passed.
const evidenceOk = emitterFindings.length === 0

if (violations.length > 0) {
  line('findings', `✗ ${violations.length}`)
  console.error('')
  for (const vv of violations)
    console.error(
      `    ${relTo(vv.file)}:${vv.line}  ${vv.rule}\n      ${vv.message.split('\n')[0]}`,
    )
} else if (evidenceOk) {
  line('findings', '✓ every done-item reconciled')
} else {
  line('findings', '— no findings, but this run carries no evidence (see below)')
}

if (emitterFindings.length > 0) {
  console.error('')
  console.error('  evidence:')
  for (const v of emitterFindings) console.error(`    ${v.ruleId ?? ''}  ${v.message}`)
  // The kernel's remedy names `expectEmpty: true` and `.expectEmpty()`, which
  // are a preset's and a builder's escapes. Neither exists on this path, so the
  // gate says what its own remedy is rather than sending a reader to look for a
  // preset that is not here (ADR-009 rule 2).
  console.error(
    '    → in this gate that means one of its evidence members examined nothing: ' +
      `fix the check that stopped examining, or pass declaredEmpty: true to that member's collectResult.`,
  )
}

console.error('')
if (violations.length === 0 && evidenceOk) {
  console.error(
    `  ✓ honesty at close — ${doneCount} done-items across ${scanned} records ` +
      `(${scans.map((sc) => `${sc.stats.scanned} ${sc.lane.name}`).join(' + ')}), ` +
      `${readable} with a readable State, ${finishedNotClosed.examined} of them still open ` +
      `(checked for finished-but-open), 0 findings (${elapsed()})`,
  )
} else {
  // Emitter findings count toward the number, or the line reads `0 finding(s)`
  // beside a red exit — the summary contradicting the verdict.
  const n = violations.length + emitterFindings.length
  console.error(
    `  ✗ honesty at close — ${n} finding(s) across ${doneCount} done-items (${elapsed()})`,
  )
}
console.error('')

if (violations.length > 0 || emitterFindings.length > 0) process.exit(1)
