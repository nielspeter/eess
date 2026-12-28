// The recorded eess-md host cases (`cases/host/eess-md.json`, schema `eess-host-cases/1`, recorded
// by `record/md-host-cases.mjs`), replayed through the host: each scenario made again of the native
// eess-md package as an adopter makes it (its built `dist`, the engine its `@nielspeter/eess-binding`
// loads, `EESS_BINDING_PATH` to name one), and its answer compared whole with the recorded one,
// which is stock eess's and never edited. Run with stdout not a terminal, as it was recorded.
//
//   node native/conformance/replay/md-host-cases.mjs <eess-md package dir> [<eess clone>] | cat
//
// Every case is identical, or the replay fails (exit 1); a difference listed in
// `cases/host/known-differences.json` (by `eess-md.json#<key>`, with its finding and cause) is
// counted apart, and so is an intended change `cases/host/decided.json` pins under
// `replay/md-host-cases.mjs` (finding 6127), whose answer must be the pinned one.
import { existsSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { eessRoot } from '../eess-root.mjs'
import { answersOf, packageAt, scenarios } from '../record/md-host-scenarios.mjs'
import { decided } from './decided.mjs'

// Stock's answers were recorded with no workspace named. A GitHub annotation names its file from
// `GITHUB_WORKSPACE` where that holds the file (bug 1091), and CI's clone of stock stands inside its
// workspace: with the variable left in, an answer in the github format would turn on where the
// runner put the clone.
// What a run with the variable set answers is held by the kernel's
// `an_annotation_names_its_file_from_the_repository_s_folder` and the seam's
// `a_github_annotation_names_its_file_from_the_workspace_for_either_command`.
delete process.env.GITHUB_WORKSPACE

const [pkgArg, eessArg] = process.argv.slice(2)
if (pkgArg === undefined) {
  console.error('usage: md-host-cases.mjs <eess-md package dir> [<eess clone>]')
  process.exit(2)
}
const started = performance.now()
const CASES = resolve(import.meta.dirname, '../cases/host')
const recorded = JSON.parse(readFileSync(join(CASES, 'eess-md.json'), 'utf8'))
const knownPath = join(CASES, 'known-differences.json')
const listed = existsSync(knownPath) ? JSON.parse(readFileSync(knownPath, 'utf8')) : {}
const pinned = decided(CASES, ['replay/md-host-cases.mjs'])
const answers = await answersOf(await packageAt(resolve(pkgArg)), eessRoot(eessArg))

const out = { identical: 0, decided: 0, different: [], known: [], unreplayed: [] }
for (const c of recorded.cases) {
  const key = `host/eess-md.json#${c.key}`
  if (scenarios[c.key] === undefined) {
    out.unreplayed.push({ key, why: 'no scenario of that name' })
    continue
  }
  const [a, b] = [JSON.stringify(c.answer), JSON.stringify(answers[c.key])]
  pinned.judge(`eess-md.json#${c.key}`, a !== b, listed[`eess-md.json#${c.key}`] !== undefined, () => answers[c.key])
  if (a === b) out.identical++
  else if (listed[`eess-md.json#${c.key}`] !== undefined) out.known.push({ key, why: listed[`eess-md.json#${c.key}`].cause })
  else if (pinned.has(`eess-md.json#${c.key}`)) out.decided++
  else out.different.push({ key, recorded: a, replayed: b })
}
// An entry that hides no difference fails the replay (finding 0014): its case identical now, or no
// case of eess-md.json named so.
out.stale = Object.keys(listed)
  .filter((id) => id.startsWith('eess-md.json#'))
  .flatMap((id) => {
    const c = recorded.cases.find((x) => `eess-md.json#${x.key}` === id)
    if (pinned.has(id)) return [`${id}: listed, and decided too: an intended change is pinned in decided.json, never known`]
    if (c === undefined) return [`${id}: listed, but names no case`]
    return JSON.stringify(c.answer) === JSON.stringify(answers[c.key]) ? [`${id}: listed, but identical now`] : []
  })
  .concat(pinned.finish(true))

const summary = { identical: out.identical, decided: out.decided, decidedByRecord: pinned.summary().byRecord, different: out.different.length, known: out.known.length, stale: out.stale.length, unreplayed: out.unreplayed.length, seconds: Number(((performance.now() - started) / 1000).toFixed(2)) }
console.log(JSON.stringify(summary))
for (const d of out.different) console.log(`DIFFERENT ${d.key}\n  recorded ${d.recorded}\n  replayed ${d.replayed}`)
for (const u of out.unreplayed) console.log(`UNREPLAYED ${u.key}: ${u.why}`)
for (const k of out.known) console.log(`KNOWN ${k.key}: ${k.why}`)
for (const s of out.stale) console.log(`STALE ${s}`)
process.exit(out.different.length + out.unreplayed.length + out.stale.length === 0 ? 0 : 1)
