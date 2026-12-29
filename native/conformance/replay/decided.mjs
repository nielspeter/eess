// The decided answers of a case folder (`decided.json`, SCHEMA.md "Decided answers", finding 6127)
// for the Node replays, as `decided.rs` is for the Rust runners: a comparison the native release
// answers otherwise than stock on purpose has its new answer pinned beside the stock case, with the
// record that decided it, and the replay compares native's answer with the pinned one. Stock's
// answer is never edited.
//
// An entry fails the replay when its record is missing or names no record, when native answers it
// as stock does (the pin would equal stock's), when native's answer is not the pinned one (naming the
// record), or, on a complete run, when no comparison is keyed by it (no longer used).
//
// `DECIDE_FROM_NATIVE=<file>`: also append, as JSON lines, native's answer to every comparison the
// known list holds and that differs, for `proto/conformance/decide.mjs`; a pinned answer is never
// written again from native.
import { appendFileSync, existsSync, readFileSync, readdirSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'

/**
 * The lab's records, the nearest above `dir`: its `work/findings`, or, where the cases moved out of
 * the lab, the index of their numbers and states written beside them (`lab-records.json`, finding
 * 6131).
 */
function recordsNear(dir) {
  for (let at = resolve(dir); ; at = dirname(at)) {
    if (existsSync(join(at, 'work', 'findings'))) return { folder: join(at, 'work', 'findings') }
    const index = join(at, 'lab-records.json')
    if (existsSync(index)) return { index, states: JSON.parse(readFileSync(index, 'utf8')).records ?? {} }
    if (dirname(at) === at) return undefined
  }
}

/** The folder of this repository's bug records, the nearest `work/bugs` above `dir`, or undefined. */
function bugsNear(dir) {
  for (let at = resolve(dir); ; at = dirname(at)) {
    if (existsSync(join(at, 'work', 'bugs'))) return join(at, 'work', 'bugs')
    if (dirname(at) === at) return undefined
  }
}

/**
 * Why `record` names no record, or null: `finding NNNN`, a record of the lab, or `bug NNNN`, a bug
 * record of this repository (`work/bugs/` or `work/bugs/fixed/`), as new work cites this
 * repository's records (bug 0725).
 */
function recordProblem(records, record, dir) {
  const bug = /^bug (\d{4})$/.exec(record ?? '')
  if (bug !== null) {
    const folder = bugsNear(dir)
    const found = folder !== undefined && [folder, join(folder, 'fixed')].some((d) => existsSync(d) && readdirSync(d).some((n) => n.startsWith(`${bug[1]}-`) && n.endsWith('.md')))
    return found ? null : `${record} has no record in ${folder ?? 'work/bugs'}`
  }
  const m = /^finding (\d{4})$/.exec(record ?? '')
  if (m === null) return `\`record\` is ${JSON.stringify(record)}, not \`finding NNNN\` or \`bug NNNN\` (the record that decided the change)`
  if (records === undefined) return null
  if (records.index !== undefined) return m[1] in records.states ? null : `${record} has no record in ${records.index}`
  const found = [records.folder, join(records.folder, 'closed')].some((d) => existsSync(d) && readdirSync(d).some((n) => n.startsWith(`${m[1]}-`) && n.endsWith('.md')))
  return found ? null : `${record} has no record in ${records.folder}`
}

/** Where two answers first differ, by path. */
function firstDifference(want, got, at = 'answer') {
  if (want !== null && got !== null && typeof want === 'object' && typeof got === 'object' && Array.isArray(want) === Array.isArray(got)) {
    for (const k of new Set([...Object.keys(want), ...Object.keys(got)])) {
      if (JSON.stringify(want[k]) !== JSON.stringify(got[k])) return firstDifference(want[k], got[k], `${at}.${k}`)
    }
  }
  const cut = (v) => { const t = JSON.stringify(v) ?? 'none'; return t.length > 200 ? `${t.slice(0, 200)}…` : t }
  return `${at}: pinned ${cut(want)}, native ${cut(got)}`
}

/**
 * The pins under `section` (`[]` for a list keyed at its top, `['replay/ts-host-cases.mjs']`) of
 * `dir`'s `decided.json`. `expand` fills a pinned answer's placeholders before it is compared (a
 * folder only this run knows, such as the `typescript` the tree's eess-ts resolves): the answer
 * native gives is compared whole with the pin so filled, never normalised itself. `name` is another file
 * that holds the pins, where a replay's own list does (`ts-findings.files.json`).
 */
export function decided(dir, section, expand = (answer) => answer, name = 'decided.json') {
  const file = join(dir, name)
  const pins = new Map()
  const problems = []
  const seen = new Map()
  const captured = new Map()
  const capture = process.env.DECIDE_FROM_NATIVE
  if (existsSync(file)) {
    let at = JSON.parse(readFileSync(file, 'utf8'))
    for (const s of section) at = at?.[s]
    const records = recordsNear(dir)
    for (const [key, entry] of Object.entries(at ?? {})) {
      if (section.length === 0 && key === 'about') continue
      const answer = 'answer' in entry ? entry.answer : Array.isArray(entry.answers) && entry.answers.length > 1 ? entry.answers : undefined
      if (answer === undefined) {
        problems.push(`${key}: DECIDED WITHOUT AN ANSWER: an entry holds \`answer\` (or \`answers\`, two or more)`)
        continue
      }
      const why = recordProblem(records, entry.record, dir)
      if (why !== null) problems.push(`${key}: DECIDED WITHOUT A RECORD: ${why}`)
      pins.set(key, { record: entry.record, answer: expand(answer) })
    }
  }
  return {
    has: (key) => pins.has(key),
    /** A comparison of `key`: whether it differs from stock, whether the known list holds it, and native's answer (asked only when needed). */
    judge(key, differs, listed, answer) {
      if (pins.has(key)) {
        const s = seen.get(key) ?? { differs: [], answers: [] }
        s.differs.push(differs)
        s.answers.push(answer())
        seen.set(key, s)
      } else if (listed && capture !== undefined && differs) {
        captured.set(key, [...(captured.get(key) ?? []), answer()])
      }
    },
    /** The problems of this run; `complete` when every comparison the list can name was made. */
    finish(complete) {
      const out = [...problems]
      for (const [key, pin] of pins) {
        const s = seen.get(key)
        if (s === undefined) {
          if (complete) out.push(`${key} (${pin.record}): DECIDED BUT NO LONGER USED: no comparison this replay makes is keyed so; remove the pin, or record the case again`)
          continue
        }
        if (!s.differs.includes(true)) {
          out.push(`${key} (${pin.record}): DECIDED BUT EQUAL TO STOCK: native answers as stock 8595143 did, so the pinned answer is not a change; remove the pin`)
          continue
        }
        const got = s.answers.length === 1 ? s.answers[0] : s.answers
        if (JSON.stringify(got) !== JSON.stringify(pin.answer)) {
          out.push(`${key} (${pin.record}): DECIDED ANSWER CHANGED: native no longer answers what ${pin.record} decided; ${firstDifference(pin.answer, got)}`)
        }
      }
      if (capture !== undefined && captured.size > 0) {
        appendFileSync(capture, [...captured].map(([key, answers]) => `${JSON.stringify({ file, section, key, answers })}\n`).join(''))
      }
      return out
    },
    /** The pinned comparisons this run met, per record. */
    summary() {
      const by = {}
      for (const [key, pin] of pins) if (seen.has(key)) by[pin.record] = (by[pin.record] ?? 0) + 1
      return { decided: Object.values(by).reduce((a, b) => a + b, 0), byRecord: by }
    },
  }
}
