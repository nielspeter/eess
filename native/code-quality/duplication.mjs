// Duplicated lines per crate, from jscpd's JSON report (`jscpd --absolute --reporters json`).
//   node code-quality/duplication.mjs <jscpd-report.json> <crates-dir> <out.json>
// Duplicated lines are jscpd's: the length of each clone, summed (2.66% means what jscpd says it means).
// A file belongs to the crate whose crates/<name>/ folder holds it; a clone between two crates counts in
// both.
// A crate's lines are those of its .rs files under src/ (what jscpd scanned); vendored code is not
// scanned (run.sh passes jscpd --ignore '**/vendor/**'), and a clone in a path with /vendor/ is
// refused here. Writes <out.json>: {crate: {lines, duplicatedLines, percentage}}, and prints it with
// the ten largest clones. Refuses when its duplicated lines disagree with jscpd's own total.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [reportFile, cratesDir, outFile] = process.argv.slice(2)
if (!reportFile || !cratesDir || !outFile) {
  console.error('usage: duplication.mjs <jscpd-report.json> <crates-dir> <out.json>')
  process.exit(2)
}
const refuse = (why) => { console.error(`duplication: REFUSED: ${why}`); process.exit(2) }
const report = JSON.parse(readFileSync(reportFile, 'utf8'))
const crateOf = (file) => file.match(/\/crates\/([^/]+)\//)?.[1]

const byCrate = {}
const lineCount = (text) => text.split('\n').length - (text.endsWith('\n') ? 1 : 0)
let scannedLines = 0
for (const crate of readdirSync(cratesDir).sort()) {
  let files
  try { files = readdirSync(join(cratesDir, crate, 'src'), { recursive: true }) } catch { continue }
  const a = (byCrate[crate] = { lines: 0, duplicatedLines: 0 })
  for (const f of files.filter((f) => f.endsWith('.rs') && !f.split('/').includes('vendor'))) {
    a.lines += lineCount(readFileSync(join(cratesDir, crate, 'src', f), 'utf8'))
  }
  scannedLines += a.lines
}

// jscpd's measure: a clone's lines (its length, as jscpd's own total counts it), once per clone; a
// clone between two crates counts in both, and is listed apart.
let duplicated = 0
let across = 0
for (const d of report.duplicates ?? []) {
  const crates = new Set()
  for (const side of [d.firstFile, d.secondFile]) {
    if (!side.name.startsWith('/')) refuse(`jscpd was not run with --absolute: ${side.name}`)
    if (side.name.includes('/vendor/')) refuse(`vendored code was scanned: ${side.name}`)
    const crate = crateOf(side.name)
    if (!byCrate[crate]) refuse(`a clone in ${side.name}, outside ${cratesDir}/*/src`)
    crates.add(crate)
  }
  for (const crate of crates) byCrate[crate].duplicatedLines += d.lines
  duplicated += d.lines
  if (crates.size > 1) across += d.lines
}
const total = report.statistics?.total ?? {}
// jscpd leaves files too short to hold a clone out of its line total, so the lines are counted here;
// the duplicated lines must agree with its own count.
if (total.duplicatedLines !== duplicated) refuse(`jscpd counts ${total.duplicatedLines} duplicated lines, its clones add up to ${duplicated}`)

const out = {}
for (const [crate, a] of Object.entries(byCrate))
  out[crate] = { ...a, percentage: a.lines === 0 ? 0 : Math.round((10000 * a.duplicatedLines) / a.lines) / 100 }
writeFileSync(outFile, JSON.stringify(out, null, 2) + '\n')
console.log(`${'crate'.padEnd(28)} ${'lines'.padStart(7)} ${'duplicated'.padStart(10)} ${'%'.padStart(6)}`)
for (const [crate, a] of Object.entries(out))
  console.log(`${crate.padEnd(28)} ${String(a.lines).padStart(7)} ${String(a.duplicatedLines).padStart(10)} ${a.percentage.toFixed(2).padStart(6)}`)
console.log(`${'all'.padEnd(28)} ${String(scannedLines).padStart(7)} ${String(duplicated).padStart(10)} ${((100 * duplicated) / scannedLines).toFixed(2).padStart(6)}` +
  `  (${total.clones} clones; ${across} lines in clones between two crates, counted in both)`)
const rel = (f) => f.replace(/^.*\/(crates\/)/, '$1')
const clones = (report.duplicates ?? [])
  .map((d) => ({ lines: d.lines, a: `${rel(d.firstFile.name)}:${d.firstFile.start}`, b: `${rel(d.secondFile.name)}:${d.secondFile.start}` }))
  .sort((x, y) => y.lines - x.lines)
  .slice(0, 10)
if (clones.length) {
  console.log('\nlargest clones:')
  for (const c of clones) console.log(`  ${String(c.lines).padStart(5)}  ${c.a}  =  ${c.b}`)
}
