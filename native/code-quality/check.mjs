// The code-quality ratchet: the last report's lint counts and duplicated lines per crate against
// code-quality/baseline.json.
//   node code-quality/check.mjs <lints.json> <duplication.json> <baseline.json>
// Fails (exit 1) when a count grows above its baseline, naming the crate and the lint (or the
// duplicated lines), or when a crate or lint is in one file and not the other. Refuses (exit 2) a file
// that cannot be read. A count below its baseline passes, with a note to lower the baseline: that is a
// deliberate edit of baseline.json, never done here.
import { readFileSync } from 'node:fs'

const [lintsFile, dupFile, baselineFile] = process.argv.slice(2)
const refuse = (why) => { console.error(`quality check: REFUSED: ${why}`); process.exit(2) }
const read = (file, what) => {
  if (!file) refuse(`no ${what} file given (usage: check.mjs <lints.json> <duplication.json> <baseline.json>)`)
  try { return JSON.parse(readFileSync(file, 'utf8')) } catch (e) { refuse(`cannot read the ${what} ${file} (run: code-quality/run.sh report): ${e.message}`) }
}
const lints = read(lintsFile, 'lint report').counts
const dup = read(dupFile, 'duplication report')
const baseline = read(baselineFile, 'baseline')
if (!lints || !baseline.lints || !baseline.duplication) refuse(`${baselineFile} needs "lints" and "duplication", the report needs "counts"`)

const failures = []
const lowers = []
const compare = (what, now, base) => {
  if (typeof now !== 'number') return failures.push(`${what}: in the baseline, missing from the report`)
  if (typeof base !== 'number') return failures.push(`${what}: measured (${now}), but has no baseline (add it to ${baselineFile})`)
  if (now > base) failures.push(`${what}: ${now}, up from the baseline ${base}`)
  else if (now < base) lowers.push(`${what}: ${now}, below the baseline ${base}`)
}
const crates = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].sort()
for (const crate of crates(baseline.lints, lints)) {
  const b = baseline.lints[crate] ?? {}
  const n = lints[crate] ?? {}
  for (const lint of crates(b, n)) compare(`${crate} ${lint}`, n[lint], b[lint])
}
for (const crate of crates(baseline.duplication, dup))
  compare(`${crate} duplicated lines`, dup[crate]?.duplicatedLines, baseline.duplication[crate]?.duplicatedLines)

for (const l of lowers) console.log(`LOWER THE BASELINE: ${l}`)
if (failures.length) {
  for (const f of failures) console.error(`QUALITY CHECK FAILED: ${f}`)
  process.exit(1)
}
const total = (o) => Object.values(o).reduce((s, c) => s + Object.values(c).reduce((x, y) => x + y, 0), 0)
console.log(`quality check: green (${Object.keys(lints).length} crates; ${total(lints)} lint warnings, ` +
  `${Object.values(dup).reduce((s, c) => s + c.duplicatedLines, 0)} duplicated lines counted per crate; none above the baseline)`)
