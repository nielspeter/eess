// eess-mermaid's command-line tests (`cases/mermaid-cli-tests/cli.json`, schema `eess-run-cases/1`,
// recorded from stock 8595143 by `record/mermaid-cli-tests.mjs`) replayed through the native
// eess-mermaid package (finding 5954): each case's folder made again, the package's command line run
// as the recorder ran stock's (its `src` and the modules linked where the rule files reach them), on
// the engine its `@nielspeter/eess-binding` loads (`EESS_BINDING_PATH` to name one), and its exit
// code, stdout and stderr (the elapsed time blanked, the folder said `<ROOT>`) compared with the
// recorded ones, which are stock's and never edited, once `looked.mjs` has taken out of the native run's how much each rule looked
// at (plan 1285). The Rust runner replays the same cases on
// eess-mermaid-native's binary; this replays them on the host's `check` and `explain`, which hand
// each rule's receipt to the library (`{"op":"run","run":"eess-mermaid"}`, `eess-mermaid-explain`).
//
//   node native/conformance/replay/mermaid-cli-tests.mjs <assembled eess tree> [<scratch dir>]
//
// Every run is identical, or listed with its cause in `cases/mermaid-cli-tests/known-differences.json`
// (by the case's label), or pinned in `decided.json` beside it (by the case's label, its answer the
// pinned one, finding 6127), or the replay fails (exit 1); a listed run that is identical is stale
// and fails it too.
//
// A version answer is compared as the package's own (`SCHEMA.md`, "Decided answers"): a recorded stdout
// that is exactly stock's `packages/mermaid/package.json` version (read from stock's clone at the
// recorded commit: `EESS_ROOT`, else `native/eess-stock`) is `<VERSION>\n`, and so is a stdout that
// is exactly the version of the tree's own `packages/mermaid/package.json`; any other answer as it is.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { execFileSync, spawnSync } from 'node:child_process'
import { decided } from './decided.mjs'
import { eessRoot } from '../eess-root.mjs'
import { withoutLookedOfEach } from './looked.mjs'

const [treeArg, scratchArg] = process.argv.slice(2)
if (treeArg === undefined) {
  console.error('usage: mermaid-cli-tests.mjs <assembled eess tree> [<scratch dir>]')
  process.exit(2)
}
const TREE = resolve(treeArg)
const CLI = join(TREE, 'node_modules/.bin/eess-mermaid')
const TOKEN = '<ROOT>'
const started = performance.now()
const doc = JSON.parse(readFileSync(join(import.meta.dirname, '../cases/mermaid-cli-tests/cli.json'), 'utf8'))
if (doc.schema !== 'eess-run-cases/1') throw new Error(`not a run-case file: ${doc.schema}`)
const blank = new RegExp(doc.blank.pattern, doc.blank.flags)
const scratch = scratchArg === undefined ? mkdtempSync(join(tmpdir(), 'mermaid-cli-')) : resolve(scratchArg)
// The variables a report reads from the caller's terminal are the recorder's: none (`cleanEnv`).
const env = { ...process.env }
for (const k of ['CI', 'GITHUB_ACTIONS', 'GITHUB_WORKSPACE', 'FORCE_COLOR', 'NO_COLOR', 'TERM']) delete env[k]

// The package's version on each side: stock's at the recorded commit, and the tree's own.
const versionOf = (text) => {
  const version = JSON.parse(text).version
  if (typeof version !== 'string') throw new Error('packages/mermaid/package.json names no version')
  return version
}
const stockVersion = versionOf(
  execFileSync('git', ['-C', eessRoot(), 'show', `${doc.eess.commit}:packages/mermaid/package.json`], { encoding: 'utf8' }),
)
const treeVersion = versionOf(readFileSync(join(TREE, 'packages/mermaid/package.json'), 'utf8'))
const asVersion = (stdout, version) => (stdout === `${version}\n` ? '<VERSION>\n' : stdout)

const knownPath = join(import.meta.dirname, '../cases/mermaid-cli-tests/known-differences.json')
const listed = existsSync(knownPath) ? JSON.parse(readFileSync(knownPath, 'utf8')) : {}
const pinned = decided(dirname(knownPath), [])
let pinnedRuns = 0
let identical = 0
const differing = []
const known = []
const stale = []
for (const [n, c] of doc.cases.entries()) {
  const root = join(scratch, String(n).padStart(2, '0'))
  rmSync(root, { recursive: true, force: true })
  for (const d of c.dirs ?? []) mkdirSync(join(root, d), { recursive: true })
  for (const [rel, file] of Object.entries(c.files)) {
    if (file.text === undefined) throw new Error(`${c.label}: ${rel} is not text, which this replay does not make`)
    mkdirSync(dirname(join(root, rel)), { recursive: true })
    writeFileSync(join(root, rel), file.rooted ? file.text.replaceAll(TOKEN, root) : file.text)
  }
  // As the recorder ran stock's command line: the dialect's source and the modules linked.
  const pkg = join(root, 'eess/packages/mermaid')
  mkdirSync(pkg, { recursive: true })
  symlinkSync(join(TREE, 'packages/mermaid/src'), join(pkg, 'src'))
  symlinkSync(join(TREE, 'packages/mermaid/node_modules'), join(pkg, 'node_modules'))
  symlinkSync(join(TREE, 'node_modules'), join(root, 'eess/node_modules'))
  for (const run of c.runs) {
    // `--plans` is the native binary's: the host reads the rule files themselves.
    const args = []
    for (let i = 0; i < run.args.length; i++) {
      if (run.args[i] === '--plans') { i++; continue }
      args.push(run.args[i].replaceAll(TOKEN, root))
    }
    const r = spawnSync(CLI, args, { cwd: join(root, run.cwd), env, encoding: 'utf8', maxBuffer: 1 << 28 })
    const said = (s) => withoutLookedOfEach((s ?? '').split(root).join(TOKEN).replace(blank, doc.blank.replacement))
    const got = { exit: r.status, stdout: asVersion(said(r.stdout), treeVersion), stderr: said(r.stderr) }
    const want = { exit: run.exit, stdout: asVersion(run.stdout, stockVersion), stderr: run.stderr }
    const same = JSON.stringify(got) === JSON.stringify(want)
    pinned.judge(c.label, !same, listed[c.label] !== undefined, () => got)
    if (same && listed[c.label] !== undefined) stale.push(c.label)
    else if (same) identical++
    else if (listed[c.label] !== undefined) known.push({ case: c.label, why: listed[c.label].cause })
    else if (pinned.has(c.label)) pinnedRuns++
    else differing.push({ case: c.label, run: run.name, got, want })
  }
}
if (scratchArg === undefined) rmSync(scratch, { recursive: true, force: true })
for (const d of differing) console.log(`DIFFERENT ${d.case}: ${d.run}\n  got  ${JSON.stringify(d.got)}\n  want ${JSON.stringify(d.want)}`)
for (const k of known) console.log(`KNOWN ${k.case}: ${k.why}`)
for (const k of stale) console.log(`STALE ${k}: listed in known-differences.json, and identical`)
const pins = pinned.finish(true)
for (const p of pins) console.log(`DECIDED ${p}`)
console.log(JSON.stringify({ runs: identical + pinnedRuns + differing.length + known.length + stale.length, identical, decided: pinnedRuns, known: known.length, different: differing.length, stale: stale.length, seconds: Number(((performance.now() - started) / 1000).toFixed(1)) }))
process.exit(differing.length === 0 && stale.length === 0 && pins.length === 0 ? 0 : 1)
