#!/usr/bin/env node
/**
 * ADR-027 clauses 2 and 3 (plan 0686, task 76): each dialect's rule-writing API is described once, in
 * `native/api/<dialect>.json`, and every host language's builders are generated from it. This gate does
 * both again and fails on a difference:
 *
 * - **the descriptions** of the kernel and the five TypeScript dialects, extracted again from the
 *   TypeScript builders (`scripts/api/extract.mjs`): a method, a function, an option added, changed or
 *   taken out in TypeScript with the description left as it was is `api/description-differs`, one
 *   finding for each; what the extractor cannot read is `api/not-read`, never a smaller description;
 * - **the generated builders**, written again from the checked-in descriptions
 *   (`scripts/api/emit-python.mjs`): a line edited by hand is `api/builder-differs`. eess-py's
 *   description is its API's source, so its builder is all there is to compare;
 * - **every host has every dialect's builders** (clause 1), or names the record that says when
 *   (`NOT_YET`): `api/host-without-a-dialect`, and a name there no longer needs is `api/not-yet-stale`.
 *
 * That the descriptions are what the format says is the seam's test (`api_schema.rs`), and that the
 * extractor sees what a recorded plan holds is `scripts/api/api.test.mjs`, which `check:api` runs after
 * this.
 *
 * Run: `npm run check:api` (`--format json` puts every finding on stdout). It reads the packages'
 * `src`, so it needs no build. Exits non-zero on any finding.
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { counts, extractAll, written } from './api/extract.mjs'
import { TARGETS, generated } from './api/emit-python.mjs'
import { ROOT } from './api/recorders.mjs'

const NAME = 'api'
const FOLDER = 'native/api'
const REGENERATE = 'Run `npm run generate:api` and commit what it writes, if the change is meant.'

/** The hosts eess writes rules in, and the dialects each has builders for. */
const HOSTS = {
  Python: new Set(TARGETS.map(([dialect]) => dialect)),
}
const PLAN = 'work/plans/0686-eess-py-the-python-dialect-on-the-native-engine.md'
/** `<host> <dialect>` with no builders yet, and where that is planned (ADR-027 clause 1). */
export const NOT_YET = new Map([
  ['Python kernel', `${PLAN}, task 82`],
  ['Python eess-md', `${PLAN}, task 82`],
  ['Python eess-gherkin', `${PLAN}, task 82`],
  ['Python eess-mermaid', `${PLAN}, task 82`],
  ['Python eess-crossvalidate', `${PLAN}, task 82`],
  ['Python eess-ts', `${PLAN}, "Out of scope"`],
  ['TypeScript eess-py', `${PLAN}, "Out of scope"`],
])

/** A description as its items: what each is called → `{ text, file }`. */
function itemsOf(api) {
  const items = new Map()
  const add = (name, value, file) => items.set(name, { text: JSON.stringify(value), file })
  const { classes, functions, options, reExports, unrecorded, ...head } = api
  add('its heading (format, package, source)', head)
  for (const c of classes) {
    add(`class ${c.name}`, { ...c, methods: c.methods.map((m) => m.name) }, c.file)
    for (const m of c.methods) add(`${c.name}.${m.name}()`, m, c.file)
  }
  for (const f of functions) add(`${f.name} (${f.file})`, f, f.file)
  for (const o of options) add(`the option shape ${o.name}`, o, o.file)
  for (const r of reExports ?? []) add(`the re-export ${r.name}`, r)
  for (const n of unrecorded ?? []) add(`the unrecorded export ${n}`, n)
  return items
}

/** The findings of one description: what the TypeScript says and what is checked in, item by item. */
function differences(api, text) {
  const file = `${FOLDER}/${api.dialect}.json`
  const finding = (item, message) => ({
    ruleId: 'api/description-differs',
    file: item?.file ?? file,
    message: `${api.dialect}: ${message}`,
    suggestion: REGENERATE,
  })
  let before
  try {
    before = itemsOf(JSON.parse(text))
  } catch (error) {
    return [finding(undefined, `${file} cannot be read as a description: ${String(error)}`)]
  }
  const now = itemsOf(api)
  const out = []
  for (const [name, item] of now) {
    const was = before.get(name)
    if (!was) out.push(finding(item, `${name} is in the TypeScript and not in ${file}`))
    else if (was.text !== item.text)
      out.push(finding(item, `${name} is not as ${file} describes it`))
  }
  for (const [name, item] of before)
    if (!now.has(name)) out.push(finding(item, `${name} is in ${file} and not in the TypeScript`))
  if (out.length === 0)
    out.push(finding(undefined, `${file} is not written as the extractor writes it`))
  return out
}

/** The first line two texts differ on, from 1. */
function firstDifference(a, b) {
  const [x, y] = [a.split('\n'), b.split('\n')]
  return x.findIndex((line, i) => line !== y[i]) + 1 || x.length + 1
}

/**
 * Every finding of the gate, and what it looked at. `overlay` maps a file's absolute path to the text to
 * read in its place, `null` for a file that is not there: the non-vacuity fixtures plant a defect so,
 * with no file of the tree touched. `notYet`: `NOT_YET`, or a fixture's.
 */
export function apiFindings(overlay = new Map(), notYet = NOT_YET) {
  const read = (file) => {
    const path = join(ROOT, file)
    if (overlay.has(path)) return overlay.get(path) ?? undefined
    return existsSync(path) ? readFileSync(path, 'utf8') : undefined
  }
  const findings = []
  const { descriptions, refusals } = extractAll(
    new Map([...overlay].filter(([, text]) => text !== null)),
  )
  for (const refusal of refusals) {
    const [, file, line, message] = /^(\S+?)(?::(\d+))?: (.*)$/s.exec(refusal)
    findings.push({
      ruleId: 'api/not-read',
      file,
      line: Number(line ?? 1),
      message,
      suggestion:
        "Write it as the family's recorder is used beside it, or teach scripts/api/recorders.mjs to read it.",
    })
  }
  const known = new Set()
  for (const api of descriptions) {
    const file = `${FOLDER}/${api.dialect}.json`
    known.add(file)
    // Read in part, the TypeScript says less than it does: only what could not be read is reported.
    if (refusals.length > 0) continue
    const text = read(file)
    if (text === undefined)
      findings.push({
        ruleId: 'api/description-differs',
        file,
        message: `${api.dialect} has no description`,
        suggestion: REGENERATE,
      })
    else if (text !== written(api)) findings.push(...differences(api, text))
  }
  // A dialect whose description is its source (eess-py's): one a host's builders are generated from.
  for (const [dialect] of TARGETS) known.add(`${FOLDER}/${dialect}.json`)
  for (const name of readdirSync(join(ROOT, FOLDER))) {
    const file = `${FOLDER}/${name}`
    if (name.endsWith('.schema.json') || known.has(file)) continue
    findings.push({
      ruleId: 'api/description-differs',
      file,
      message: `${file} describes no dialect the extractor reads or a builder is generated from`,
      suggestion: 'Remove the file, or generate its builders (scripts/api/emit-python.mjs).',
    })
  }
  let builders = []
  try {
    builders = generated((file) => read(file) ?? '')
  } catch (error) {
    findings.push({
      ruleId: 'api/builder-differs',
      file: 'scripts/api/emit-python.mjs',
      message: `the builders cannot be generated: ${error instanceof Error ? error.message : String(error)}`,
      suggestion: 'Correct the description the message names, or teach the emitter its shape.',
    })
  }
  for (const { target, from, text } of builders) {
    const now = read(target)
    if (now === text) continue
    findings.push({
      ruleId: 'api/builder-differs',
      file: target,
      line: now === undefined ? 1 : firstDifference(now, text),
      message:
        now === undefined
          ? `${target} is not there, and is generated from ${from}`
          : `${target} is not what its description gives (${from})`,
      suggestion: `Edit ${from}, not the generated file, then run \`npm run generate:api\` and commit what it writes.`,
    })
  }
  findings.push(...hostsWithout([...known], notYet))
  return { findings, descriptions, builders, sources: sourcesOf(descriptions) }
}

/** The dialects a host has no builders for, less those `notYet` names; and its stale names. */
function hostsWithout(files, notYet) {
  const dialects = files.map((f) => f.slice(FOLDER.length + 1, -'.json'.length))
  const source = new Set(dialects.filter((d) => !TARGETS.some(([t]) => t === d)))
  const missing = Object.entries({ TypeScript: source, ...HOSTS }).flatMap(([host, has]) =>
    dialects.filter((d) => !has.has(d)).map((d) => `${host} ${d}`),
  )
  const file = 'scripts/check-api.mjs'
  return [
    ...missing
      .filter((m) => !notYet.has(m))
      .map((m) => ({
        ruleId: 'api/host-without-a-dialect',
        file,
        message: `${m}: the host has no generated builders for the dialect, and no record says when`,
        suggestion:
          'Generate them, or name them in NOT_YET with the plan that will (ADR-027 clause 1).',
      })),
    ...[...notYet.keys()]
      .filter((m) => !missing.includes(m))
      .map((m) => ({
        ruleId: 'api/not-yet-stale',
        file,
        message: `NOT_YET names ${m}, which is there now`,
        suggestion: `Take ${m} out of NOT_YET.`,
      })),
  ]
}

const sourcesOf = (descriptions) =>
  new Set(
    descriptions.flatMap((d) => [...d.classes, ...d.functions, ...d.options].map((x) => x.file)),
  )

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const started = performance.now()
  const { findings, descriptions, builders, sources } = apiFindings()
  const all = descriptions.map(counts)
  const sum = (key) => all.reduce((n, c) => n + c[key], 0)
  const looked =
    `${String(descriptions.length)} descriptions extracted again from ${String(sources.size)} source files ` +
    `(${String(sum('classes'))} step classes, ${String(sum('methods'))} methods, ${String(sum('entries'))} entries, ` +
    `${String(sum('recorded'))} recorded functions, ${String(sum('options'))} option shapes) · ` +
    `${String(builders.length)} generated files written again`
  const elapsed = `${((performance.now() - started) / 1000).toFixed(2)}s`
  const at = process.argv.indexOf('--format')
  if (at >= 0 && process.argv[at + 1] === 'json') {
    const violations = findings.map((f) => ({ severity: 'error', line: 1, ...f }))
    process.stdout.write(`${JSON.stringify({ violations }, null, 2)}\n`)
  } else {
    for (const f of findings)
      console.error(
        `✗ ${NAME} — ${f.message}\n  ${f.file}:${String(f.line ?? 1)}  [${f.ruleId}]\n  Fix: ${f.suggestion}`,
      )
  }
  if (findings.length > 0) {
    console.error(`✗ ${NAME} — ${String(findings.length)} finding(s) over ${looked} (${elapsed})`)
    process.exit(1)
  }
  console.error(
    `✓ ${NAME} — ${looked} · 0 differences, ${String(sum('kindless'))} steps whose kind only the engine says (${elapsed})`,
  )
}
