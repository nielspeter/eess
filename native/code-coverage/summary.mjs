// Per-crate coverage from an lcov file (`cargo llvm-cov report --lcov`, then code-coverage/shipped.mjs).
//   node code-coverage/summary.mjs <file.lcov> [--json | --top N]
// Prints lines and functions per crate under crates/; vendored code, tests and examples are expected to be
// filtered out by the report's --ignore-filename-regex already, and test modules by shipped.mjs.
// A line is counted once (its DA record); a function by the line it starts on, covered when any of its
// instantiations ran (lcov names no column, so two closures that start on one line count once).
//   --json    the same per crate as JSON (percentages to 0.1, and the covered/count pairs the check reads)
//   --top N   per crate, the N files with the most uncovered lines
import { readFileSync } from 'node:fs'

const [file, flag, arg] = process.argv.slice(2)
const byCrate = {}
const files = {}
for (const r of readFileSync(file, 'utf8').split(/^end_of_record\n?/m)) {
  const m = r.match(/^SF:.*crates\/([^/]+)\/(.*)$/m)
  if (!m) continue
  const da = [...r.matchAll(/^DA:\d+,(\d+)/gm)]
  const lines = [da.filter((d) => d[1] !== '0').length, da.length]
  const ran = new Set([...r.matchAll(/^FNDA:([1-9]\d*),(.*)$/gm)].map((d) => d[2]))
  const starts = new Map()
  for (const f of r.matchAll(/^FN:(\d+),(.*)$/gm)) starts.set(f[1], (starts.get(f[1]) ?? false) || ran.has(f[2]))
  const functions = [[...starts.values()].filter(Boolean).length, starts.size]
  const a = (byCrate[m[1]] ??= { files: 0, lines: [0, 0], functions: [0, 0] })
  a.files++
  for (const [k, v] of [['lines', lines], ['functions', functions]]) for (const i of [0, 1]) a[k][i] += v[i]
  ;(files[m[1]] ??= []).push({ file: m[2], covered: lines[0], count: lines[1] })
}
const total = { files: 0, lines: [0, 0], functions: [0, 0] }
for (const a of Object.values(byCrate)) {
  total.files += a.files
  for (const k of ['lines', 'functions']) for (const i of [0, 1]) total[k][i] += a[k][i]
}
const pct = ([c, n]) => (n === 0 ? 0 : Math.round((1000 * c) / n) / 10)
if (flag === '--json') {
  const out = {}
  for (const [k, a] of Object.entries({ ...byCrate, all: total }))
    out[k] = {
      lines: pct(a.lines), functions: pct(a.functions),
      linesCovered: a.lines[0], linesCount: a.lines[1], functionsCovered: a.functions[0], functionsCount: a.functions[1],
    }
  console.log(JSON.stringify(out, null, 2))
} else if (flag === '--top') {
  const n = Number(arg ?? 5)
  for (const [k, list] of Object.entries(files).sort()) {
    console.log(k)
    for (const f of list.sort((a, b) => b.count - b.covered - (a.count - a.covered)).slice(0, n))
      console.log(`  ${String(f.count - f.covered).padStart(5)} uncovered of ${String(f.count).padStart(5)} lines (${pct([f.covered, f.count]).toFixed(1).padStart(5)}%)  ${f.file}`)
  }
} else {
  const cell = (x) => `${pct(x).toFixed(1).padStart(5)}% ${String(x[0]).padStart(6)}/${String(x[1]).padEnd(6)}`
  console.log('crate'.padEnd(28), 'files', 'lines'.padEnd(20), 'functions')
  for (const [k, a] of Object.entries(byCrate).sort()) console.log(k.padEnd(28), String(a.files).padStart(5), cell(a.lines), cell(a.functions))
  console.log('all'.padEnd(28), String(total.files).padStart(5), cell(total.lines), cell(total.functions))
}
