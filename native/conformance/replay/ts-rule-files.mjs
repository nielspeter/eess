// The recorded eess-ts rule cases run as an eess-ts user runs them, through the native package's
// host (finding 5500): each case's rule file (`cases/ts-rule-files/`, recorded from stock eess by
// `record/ts-rule-files.mjs`) judged by the native tree's own `eess-ts check <rule file> --format
// json`, in the case's working directory of the same eess tree stock judged, the library its
// `@nielspeter/eess-binding` loads (`EESS_BINDING_PATH` to name one), TypeScript's checker the host's
// own. Each answer (exit code, stdout, stderr) is compared whole with stock's, which is never edited; but for
// what a run came to say later of how much each rule looked at (`looked.mjs`, plan 1285).
//
//   node native/conformance/replay/ts-rule-files.mjs <native eess tree> [<eess clone>]
//
// A case is identical, declined (the native answer says `eess-native declined …`: counted by its
// reason), decided (an intended change `cases/ts-rule-files/decided.json` pins by `<file>#<key>`, its
// answer the pinned one, finding 6127), known (a difference `cases/ts-rule-files/known-differences.json`
// lists by `<file>#<key>` with its finding and cause), or different. The replay fails (exit 1) on any
// declined or different case, and on a decided one whose answer is not the pinned one. A case `cases/removed-api.json` lists under `ts-rule-files` (its rule file calls eess-ts API
// the native release removed, finding 6072) is retired: counted, not run. Before it runs one, it
// fails (exit 1), naming each, where the rule-file cases' keys and the eess-ts cases they were
// recorded from disagree (finding 5837): record them again then. WIDTH runs
// that many cases side by side (default 6); WORK is where the rule files are written (default
// `rule-files` in the runners' scratch folder, `eess-root.mjs`' `scratch()`); ONLY keeps the case files whose name holds it; DIFF_OUT names
// a file for every declined, known and different case with both answers (JSON lines); CASE_TIMEOUT_MS
// ends a run that takes longer (default 60 s; a native run takes 3 s at most at load 35, stock
// about 4 to 6 s); PROGRESS a file
// each finished run is added to (its key, exit code and milliseconds).
import { appendFileSync, existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { cpus, loadavg } from 'node:os'
import { eessPin, eessRoot, scratch } from '../eess-root.mjs'
import { RECORDED, SCHEMA, judge, keyMismatches, pool, rulesDir, runEnv } from '../record/ts-rule-files-lib.mjs'
import { decided } from './decided.mjs'
import { withoutLooked } from './looked.mjs'

const [treeArg, eessArg] = process.argv.slice(2)
if (treeArg === undefined) {
  console.error('usage: ts-rule-files.mjs <native eess tree> [<eess clone>]')
  process.exit(2)
}
const tree = resolve(treeArg)
const eess = eessRoot(eessArg)
const cli = join(tree, 'packages', 'ts', 'dist', 'cli', 'bin.js')
const width = Number(process.env.WIDTH ?? 6)
const work = resolve(process.env.WORK ?? join(scratch(), 'rule-files'))
const only = process.env.ONLY
// A run that takes longer is ended and compared as what it wrote (its exit `signal SIGKILL`).
const timeoutMs = Number(process.env.CASE_TIMEOUT_MS ?? 60_000)
const started = performance.now()
const load = [loadavg()[0]]

const pin = eessPin(eess)
// The rule-file cases name their working directory by the key of the eess-ts case they were
// recorded from; when that suite is recorded again, these must be too (finding 5837).
const mismatches = keyMismatches(eess, (f) => only === undefined || f.includes(only))
if (mismatches.length > 0) {
  console.error(
    `ts-rule-files: ${mismatches.length} rule-file case key(s) do not match the eess-ts cases they were recorded from (cases/eess-ts was recorded again?).\n` +
      'Record cases/ts-rule-files again from stock: node proto/conformance/record/ts-rule-files.mjs (EESS_ROOT a clean clone at the pinned commit).\n' +
      mismatches.map((m) => `  ${m}`).join('\n'),
  )
  process.exit(1)
}
const files = readdirSync(RECORDED).filter((f) => f.endsWith('.json') && f !== 'known-differences.json' && f !== 'decided.json' && (only === undefined || f.includes(only))).sort()
const knownPath = join(RECORDED, 'known-differences.json')
const known = existsSync(knownPath) ? JSON.parse(readFileSync(knownPath, 'utf8')) : {}
const pinned = decided(RECORDED, [])
// Cases whose rule file calls API the native release removed (finding 6072): retired, not run.
const removedPath = join(RECORDED, '..', 'removed-api.json')
const removed = existsSync(removedPath) ? JSON.parse(readFileSync(removedPath, 'utf8')) : {}
let retired = 0
const cases = []
for (const file of files) {
  const data = JSON.parse(readFileSync(join(RECORDED, file), 'utf8'))
  if (data.schema !== SCHEMA) throw new Error(`${file}: schema ${data.schema}, not ${SCHEMA}`)
  if (data.eess.commit !== pin.commit) throw new Error(`${file} was recorded from eess ${data.eess.commit}; ${eess} is at ${pin.commit}`)
  // A rule file written by `record/ts-rule-files-written.mjs` carries its own working directory.
  const written = data.cases.every((c) => typeof c.cwd === 'string')
  const source = written ? { cases: [] } : JSON.parse(readFileSync(join(RECORDED, '..', '..', data.source), 'utf8'))
  const cwdOf = new Map((source.cases ?? []).map((c) => [c.key, c]))
  for (const c of data.cases) {
    const recorded = written ? c : cwdOf.get(c.key)
    if (recorded === undefined) throw new Error(`${file}#${c.key}: no case of that key in ${data.source}`)
    if (removed['ts-rule-files']?.[`${file.replace(/\.json$/, '')}#${c.key}`] !== undefined) {
      retired++
      continue
    }
    cases.push({ file, c, run: { cwd: recorded.cwd, env: recorded.env } })
  }
}

const dirs = Array.from({ length: width }, (_, i) => rulesDir(work, `native-${i}`, tree))
const env = runEnv()
let ms = 0
const answers = await pool(cases, width, async ({ file, c, run }, worker) => {
  const { ms: took, ...answer } = await judge({ cli, dir: dirs[worker], eess, c: run, rulesText: c.rulesFile, env, timeoutMs })
  ms += took
  if (process.env.PROGRESS) appendFileSync(process.env.PROGRESS, `${JSON.stringify({ key: `${file}#${c.key}`, exit: answer.exit, ms: took })}\n`)
  // What no oracle of these answers said (plan 1285).
  return { ...answer, stdout: withoutLooked(answer.stdout) }
})
load.push(loadavg()[0])

const out = { identical: 0, decided: [], declined: [], known: [], different: [] }
const details = []
// In a JSON report the rule's name is in escaped quotes.
const DECLINED = /eess-native declined rule \\?"(?:[^"\\]|\\.)*?\\?" \(([^)]*)\): ([^:\\\n]*)/
cases.forEach(({ file, c }, i) => {
  const a = answers[i]
  const key = `${file}#${c.key}`
  const same = a.exit === c.answer.exit && a.stdout === c.answer.stdout && a.stderr === c.answer.stderr
  pinned.judge(key, !same, known[key] !== undefined, () => ({ exit: a.exit, stdout: a.stdout, stderr: a.stderr }))
  if (same) {
    out.identical++
    return
  }
  const declined = DECLINED.exec(`${a.stdout}\n${a.stderr}`)
  const kind = known[key] !== undefined ? 'known' : pinned.has(key) ? 'decided' : declined !== null ? 'declined' : 'different'
  const why = known[key] !== undefined ? `${known[key].finding}: ${known[key].cause}` : kind === 'decided' ? 'decided.json' : (declined !== null ? `${declined[1]}: ${declined[2]}` : undefined)
  out[kind].push({ key, why })
  details.push({ key, kind, why, recorded: c.answer, native: a })
})
// An entry that hides no difference fails the replay (finding 0014): its case identical now, or,
// when every file was replayed, no case named so.
const compared = new Set(cases.map(({ file, c }) => `${file}#${c.key}`))
const differed = new Set(details.map((d) => d.key))
out.stale = Object.keys(known).filter((key) => key !== 'about').flatMap((key) =>
  pinned.has(key) ? [`${key}: listed, and decided too: an intended change is pinned in decided.json, never known`]
    : differed.has(key) ? [] : compared.has(key) ? [`${key}: listed, but identical now`] : only === undefined ? [`${key}: listed, but names no case`] : [],
)
// A decided answer native no longer gives, one equal to stock's, or one no case is keyed by.
out.pins = pinned.finish(only === undefined)
if (process.env.DIFF_OUT) writeFileSync(process.env.DIFF_OUT, details.map((d) => JSON.stringify(d)).join('\n') + (details.length > 0 ? '\n' : ''))

const byReason = (list) => Object.entries(Object.groupBy(list, (d) => d.why ?? '')).map(([why, l]) => ({ why, cases: l.length }))
const summary = {
  compared: cases.length,
  identical: out.identical,
  retired,
  ...(retired > 0 ? { retiredBecause: removed.reason } : {}),
  declined: out.declined.length,
  decided: out.decided.length,
  decidedByRecord: pinned.summary().byRecord,
  decidedFailing: out.pins.length,
  known: out.known.length,
  stale: out.stale.length,
  different: out.different.length,
  eess: pin.commit,
  width,
  cores: cpus().length,
  load,
  runSeconds: Math.round(ms / 1000),
  seconds: Number(((performance.now() - started) / 1000).toFixed(1)),
}
console.log(JSON.stringify(summary))
for (const d of byReason(out.declined)) console.log(`DECLINED ${d.cases}: ${d.why}`)
for (const d of byReason(out.known)) console.log(`KNOWN ${d.cases}: ${d.why}`)
for (const d of out.different) console.log(`DIFFERENT ${d.key}`)
for (const s of out.stale) console.log(`STALE ${s}`)
for (const p of out.pins) console.log(`DECIDED ${p}`)
process.exit(out.declined.length + out.different.length + out.stale.length + out.pins.length === 0 ? 0 : 1)
