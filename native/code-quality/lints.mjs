// Counts of the curated clippy lints per crate, from `cargo clippy --message-format=json` on stdin.
//   node code-quality/lints.mjs <lint,lint,...> <out.json>
// Every listed lint gets a count in every crate seen (0 when it does not fire), so a lint or crate the
// baseline lacks shows. A warning is counted once by its place (lint, file, line, column): the lib and
// a bin of one crate may report the same span. Vendored code (a path with /vendor/) is never counted.
// Writes <out.json>: { counts: {crate: {lint: n}}, items: [{lint, crate, file, line, column, message}] }
// and prints the counts, and the ten worst functions by length and by cognitive complexity.
import { readFileSync, writeFileSync } from 'node:fs'

const [lintArg, outFile] = process.argv.slice(2)
if (!lintArg || !outFile) {
  console.error('usage: lints.mjs <lint,lint,...> <out.json> < cargo-clippy.json')
  process.exit(2)
}
const lints = lintArg.split(',').map((l) => `clippy::${l}`)
const counts = {}
const items = []
const seen = new Set()
for (const line of readFileSync(0, 'utf8').split('\n')) {
  if (!line.startsWith('{')) continue
  const m = JSON.parse(line)
  if (m.reason === 'compiler-artifact' || m.reason === 'compiler-message') {
    const crate = (m.manifest_path ?? '').match(/crates\/([^/]+)\/Cargo\.toml$/)?.[1]
    if (crate && !crate.includes('vendor')) counts[crate] ??= {}
  }
  if (m.reason !== 'compiler-message') continue
  const code = m.message?.code?.code
  // An unknown lint would count 0 for ever (a lint clippy renamed or removed): refuse instead.
  if (code === 'E0602') {
    console.error(`lints: REFUSED: ${m.message.message}`)
    process.exit(2)
  }
  if (!lints.includes(code)) continue
  const span = m.message.spans.find((s) => s.is_primary) ?? m.message.spans[0]
  if (!span || span.file_name.includes('/vendor/') || span.file_name.startsWith('vendor/')) continue
  const crate = span.file_name.match(/(?:^|\/)crates\/([^/]+)\//)?.[1]
  if (!crate) continue
  const key = `${code}|${span.file_name}|${span.line_start}|${span.column_start}`
  if (seen.has(key)) continue
  seen.add(key)
  items.push({ lint: code, crate, file: span.file_name, line: span.line_start, column: span.column_start, message: m.message.message })
}
for (const crate of Object.keys(counts)) for (const l of lints) counts[crate][l] = 0
for (const it of items) counts[it.crate][it.lint] = (counts[it.crate][it.lint] ?? 0) + 1
const short = (l) => l.replace('clippy::', '')
const sorted = Object.fromEntries(
  Object.keys(counts).sort().map((c) => [c, Object.fromEntries(lints.map((l) => [short(l), counts[c][l]]))]),
)
writeFileSync(outFile, JSON.stringify({ counts: sorted, items }, null, 2) + '\n')

console.log(`${'crate'.padEnd(28)} ${lints.map((l) => short(l)).join('  ')}`)
for (const [crate, c] of Object.entries(sorted))
  console.log(`${crate.padEnd(28)} ${lints.map((l) => String(c[short(l)]).padStart(short(l).length)).join('  ')}`)
const worst = (lint, re) =>
  items
    .filter((i) => i.lint === lint)
    .map((i) => ({ ...i, n: Number(i.message.match(re)?.[1] ?? 0) }))
    .sort((a, b) => b.n - a.n)
    .slice(0, 10)
for (const [lint, re, what] of [
  ['clippy::too_many_lines', /\((\d+)\/\d+\)/, 'lines'],
  ['clippy::cognitive_complexity', /\((\d+)\/\d+\)/, 'complexity'],
]) {
  const top = worst(lint, re)
  if (top.length === 0) continue
  console.log(`\nworst by ${what}:`)
  for (const i of top) console.log(`  ${String(i.n).padStart(5)}  ${i.file}:${i.line}`)
}
