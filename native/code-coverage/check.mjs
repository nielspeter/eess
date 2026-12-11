// The coverage ratchet: merged coverage (Rust tests plus the comparison harness) per crate against
// code-coverage/baseline.json.
//   node code-coverage/check.mjs <summary.per-crate.json> <baseline.json>
// Fails (exit 1) when a crate's line or function coverage is more than 0.1 percentage points below its
// baseline, or when a crate is in one file and not the other. Refuses (exit 2) a summary or baseline
// that cannot be read or names no crate. A crate more than 1 point above its baseline passes, with a
// note to raise the baseline: that is a deliberate edit of baseline.json, never done here.
import { readFileSync } from 'node:fs'

const DROP = 0.1
const RISE = 1
const [summaryFile, baselineFile] = process.argv.slice(2)
const refuse = (why) => { console.error(`coverage check: REFUSED: ${why}`); process.exit(2) }
const read = (file, what) => {
  if (!file) refuse(`no ${what} file given (usage: check.mjs <summary.per-crate.json> <baseline.json>)`)
  let data
  try { data = JSON.parse(readFileSync(file, 'utf8')) } catch (e) { refuse(`cannot read the ${what} ${file}: ${e.message}`) }
  if (data === null || typeof data !== 'object' || Array.isArray(data)) refuse(`the ${what} ${file} is not an object of crates`)
  return data
}
const summary = read(summaryFile, 'summary')
const baseline = read(baselineFile, 'baseline')
const measured = Object.fromEntries(Object.entries(summary).filter(([k]) => k !== 'all'))
if (Object.keys(measured).length === 0) refuse(`the summary ${summaryFile} names no crate`)
if (Object.keys(baseline).length === 0) refuse(`the baseline ${baselineFile} names no crate`)

const exact = (s, k) => {
  const [c, n] = [s[`${k}Covered`], s[`${k}Count`]]
  if (!Number.isInteger(c) || !Number.isInteger(n) || n <= 0) return undefined
  return (100 * c) / n
}
const f2 = (x) => x.toFixed(2)
const failures = []
const raises = []
const lines = []
for (const crate of [...new Set([...Object.keys(baseline), ...Object.keys(measured)])].sort()) {
  const b = baseline[crate]
  const s = measured[crate]
  if (!s) { failures.push(`${crate}: in the baseline, missing from the summary`); continue }
  if (!b) { failures.push(`${crate}: measured, but has no baseline (add it to ${baselineFile})`); continue }
  for (const k of ['lines', 'functions']) {
    const now = exact(s, k)
    const base = b[k]
    if (now === undefined) { failures.push(`${crate} ${k}: the summary has no ${k}Covered/${k}Count`); continue }
    if (typeof base !== 'number') { failures.push(`${crate} ${k}: the baseline has no number`); continue }
    const delta = now - base
    lines.push(`${crate.padEnd(28)} ${k.padEnd(9)} ${f2(now).padStart(6)}%  baseline ${f2(base).padStart(6)}%  ${delta >= 0 ? '+' : ''}${f2(delta)}`)
    if (delta < -DROP - 1e-9) failures.push(`${crate} ${k}: ${f2(now)}% is ${f2(-delta)} points below the baseline ${f2(base)}% (allowed: ${DROP})`)
    else if (delta > RISE) raises.push(`${crate} ${k}: ${f2(now)}% is ${f2(delta)} points above the baseline ${f2(base)}%; raise it in ${baselineFile}`)
  }
}
console.log(lines.join('\n'))
for (const r of raises) console.log(`RAISE THE BASELINE: ${r}`)
if (failures.length) {
  for (const f of failures) console.error(`COVERAGE CHECK FAILED: ${f}`)
  process.exit(1)
}
console.log(`coverage check: green (${Object.keys(measured).length} crates, lines and functions within ${DROP} points of the baseline or above it)`)
