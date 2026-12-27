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
 * - **what the engine hands a caller's function** (`elements`, task 108), described for the hosts and said by
 *   the engine of itself (`SENT_BY`): a field that one has and the other lacks, or gives another type, is
 *   `api/element-differs`; an element a caller's function is given and no description says the fields of is
 *   listed (`UNDESCRIBED`), and the list may only get shorter: `api/element-not-described`;
 * - **every host has every dialect's builders** (clause 1), or names the record that says when
 *   (`NOT_YET`): `api/host-without-a-dialect`, and a name there no longer needs is `api/not-yet-stale`.
 *   The record is read: a plan that is gone or closed, a task it does not have or has built, is
 *   `api/not-yet-without-a-home`;
 * - **a step's kind** is in the description where the source says it; the steps where it does not are
 *   counted, and their number may only fall (`KINDLESS`): `api/steps-without-a-kind`.
 *
 * That the descriptions are what the format says is the seam's test (`api_schema.rs`). `check:api` runs
 * three tests after this. Two are for what the extractor cannot say of itself: `scripts/api/api.test.mjs`,
 * that the descriptions have what a recorded plan holds, and `scripts/api/built.test.mjs`, that they have
 * what the built packages do. The third, `scripts/api/replay.test.mjs`, is clause 4's: each recorded plan
 * written back as its rule in TypeScript makes the plan again; `node --test scripts/api/replay-python.test.mjs` holds Python to the
 * same, with an interpreter that has eess's packages installed (`EESS_PYTHON`), in CI's `py-tests`.
 *
 * Run: `npm run check:api` (`--format json` puts every finding on stdout). This reads the packages'
 * `src` and needs no build; `built.test.mjs` and `replay.test.mjs` need one. Exits non-zero on any finding.
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { counts, extractAll, written } from './api/extract.mjs'
import { TARGETS, generated } from './api/emit-python.mjs'
import { elementsNamed } from './api/python-elements.mjs'
import { ROOT } from './api/recorders.mjs'

const NAME = 'api'
const FOLDER = 'native/api'
const REGENERATE = 'Run `npm run generate:api` and commit what it writes, if the change is meant.'

/** The hosts eess writes rules in, and the dialects each has builders for. */
const HOSTS = {
  Python: new Set(TARGETS.map(([dialect]) => dialect)),
}
// The open plan whose "Out of scope" says them, since plan 0686 closed with eess-py's first release.
const PLAN = 'work/plans/1062-eess-py-after-its-first-release.md'
/**
 * `<host> <dialect>` with no builders yet, and where that is planned (ADR-027 clause 1): a plan, and its
 * `task` that builds them or, where it builds none, the words of its "Out of scope" that say what will.
 */
export const NOT_YET = new Map([
  ['Python eess-ts', { plan: PLAN, outOfScope: "**eess-ts's Python builders.**" }],
  ['TypeScript eess-py', { plan: PLAN, outOfScope: "**eess-py's TypeScript builders**" }],
])

/** Where the engine of a dialect says what it sends a caller's function: its table, as data (`elements`). */
const SENT_BY = new Map([['eess-py', 'native/crates/eess-py-native/steps.json']])

/**
 * The dialects whose description is read from TypeScript's interfaces (`extract.mjs`), and whose engine has no table of
 * what it sends: the test that asks the engine for its elements and holds the description to them, field for field
 * (plan 0686, task 83). This is a named test, run by pytest in CI, and not a comparison this gate makes: the gate holds
 * that the test is there, that its body still has the line that compares (`holds`), that it leaves out as sent to no
 * host only what is said here (`neverSent`), and that the file names every record of the description. Each failing is
 * `api/element-differs`. What the test asserts is pytest's to say.
 */
export const HELD_BY = new Map([
  [
    'eess-md',
    {
      file: 'packages/md/python/tests/test_md_functions.py',
      test: 'test_every_field_the_description_says_is_sent_and_nothing_is_sent_that_it_does_not_say',
      holds: 'assert seen == set(fields) - NEVER_SENT and NEVER_SENT <= set(fields)',
      neverSent: ['ParsedCodeBlock', 'ParsedCodeBlockVerdict'],
    },
  ],
  [
    'eess-gherkin',
    {
      file: 'packages/gherkin/python/tests/test_gherkin.py',
      test: 'test_every_field_the_description_says_of_a_scenario_is_sent_and_no_other',
      holds:
        'all(set(scenario) == {field["name"] for field in record["fields"]} for scenario in sent)',
      neverSent: [],
    },
  ],
  [
    'eess-mermaid',
    {
      file: 'packages/mermaid/python/tests/test_mermaid.py',
      test: 'test_every_field_the_description_says_of_a_class_is_sent_and_no_other',
      holds: 'all(set(drawn) == sent for drawn in said["value"])',
      neverSent: [],
    },
  ],
])

/** The body of a test of a Python file: from its `def` to the next thing at the left margin. */
function bodyOf(text, test) {
  const from = text.indexOf(`def ${test}(`)
  if (from < 0) return undefined
  const rest = text.slice(from)
  const end = rest.slice(1).search(/\n(?=\S)/)
  return end < 0 ? rest : rest.slice(0, end + 1)
}

/** The names a Python file's `NEVER_SENT = {…}` holds; none where it has no such line. */
function neverSentIn(text) {
  const [, names = ''] = /^NEVER_SENT = \{([^}]*)\}/m.exec(text) ?? []
  return [...names.matchAll(/"([^"]+)"/g)].map(([, name]) => name).sort()
}

/**
 * `<dialect> <element>`: what a caller's function is given and no description says the fields of, and the task that
 * says them. Python's class of each is empty (`elementClasses`), so a type checker refuses a function that reads one. The
 * list may only get shorter, and is empty since plan 0686's task 83: an element that is new is described with its step.
 * eess-ts's are not on it: Python has no builders of eess-ts (`NOT_YET`).
 */
export const UNDESCRIBED = {
  plan: PLAN,
  task: 83,
  elements: [],
}

/** The steps whose kind only the engine says, today: plan 0686's task 87 takes them to none. */
export const KINDLESS = 20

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
 * with no file of the tree touched. `notYet` and `undescribed`: `NOT_YET` and `UNDESCRIBED`, or a fixture's.
 */
export function apiFindings(overlay = new Map(), notYet = NOT_YET, undescribed = UNDESCRIBED) {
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
  for (const file of known) findings.push(...elementsDiffer(file, read))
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
  // The extractor answers every dialect written in TypeScript, in part where it refuses something of one.
  const typescript = new Set(descriptions.map((d) => d.dialect))
  findings.push(...hostsWithout([...known], { TypeScript: typescript, ...HOSTS }, notYet, read))
  findings.push(...notDescribed([...known], notYet, undescribed, read))
  if (refusals.length === 0) findings.push(...kindless(descriptions))
  return { findings, descriptions, builders, sources: sourcesOf(descriptions) }
}

/** Each record of a description or an engine's table, and each of its fields: what it is called → what is said of it. */
function recordsOf(elements) {
  const said = new Map()
  for (const { name, subject, fields } of elements ?? []) {
    said.set(name, { of: subject ?? 'a part of another' })
    for (const { name: field, type, optional = false, host } of fields)
      said.set(`${name}.${field}`, { type, optional, host })
  }
  return said
}

/** What the engine sends a caller's function and what the description says it does, where they differ (`elements`). */
function elementsDiffer(file, read) {
  const finding = (message, suggestion) => ({
    ruleId: 'api/element-differs',
    file,
    message,
    suggestion,
  })
  const json = (from) => {
    try {
      return JSON.parse(read(from) ?? '')
    } catch {
      return undefined
    }
  }
  const { dialect, elements } = json(file) ?? {}
  const table = SENT_BY.get(dialect)
  const holder = HELD_BY.get(dialect)
  if (table === undefined && holder !== undefined) {
    const { file: held, test, holds, neverSent } = holder
    if (elements === undefined)
      return [
        finding(`HELD_BY names ${dialect}, whose description says no elements`, 'Take it out.'),
      ]
    const text = read(held) ?? ''
    const body = bodyOf(text, test)
    const fix =
      'Put it back, or have the engine write its records out as data and name the file in SENT_BY.'
    if (body === undefined)
      return [
        finding(
          `${file} says what the engine sends (\`elements\`), and ${held} has no test ${test} that holds it to the engine`,
          fix,
        ),
      ]
    const out = []
    // The comparison itself, in the test's own body: a test that is there and compares nothing held nothing.
    if (!body.includes(holds))
      out.push(
        finding(
          `${held}: ${test} does not compare what the engine sends with ${file} any more: its body lacks \`${holds}\``,
          fix,
        ),
      )
    // What the test leaves out as sent to no host is said here too, so that a record is not left out by one edit.
    const left = neverSentIn(text)
    if (canonical(left) !== canonical([...neverSent].sort()))
      out.push(
        finding(
          `${held} leaves ${left.join(', ') || 'nothing'} out as sent to no host, and HELD_BY says ${neverSent.join(', ') || 'nothing'}`,
          'Ask the engine about the record in the test; or, where a test shows no engine sends it, say so in HELD_BY (scripts/check-api.mjs).',
        ),
      )
    // Each record by its name in the test's file: one the description gains is asked of the engine there, or is red here.
    for (const { name } of elements)
      if (!new RegExp(`\\b${name}\\b`).test(text))
        out.push(
          finding(
            `${file} describes ${name}, and ${held} does not name it: no test asks the engine about it`,
            `Ask the engine for one in ${test}, and hold its members to the description's fields.`,
          ),
        )
    return out
  }
  if (table === undefined)
    return elements === undefined
      ? []
      : [
          finding(
            `${file} says what the engine sends (\`elements\`), and nothing says what ${dialect}'s sends`,
            'Have the engine write its records out as data, and name the file in SENT_BY (scripts/check-api.mjs).',
          ),
        ]
  const sent = json(table)?.elements
  if (sent === undefined)
    return [
      finding(
        `${table} does not say what the engine sends (\`elements\`)`,
        `Write ${table} again.`,
      ),
    ]
  const [engine, described] = [recordsOf(sent), recordsOf(elements)]
  const fix = `Correct ${file} and run \`npm run generate:api\`, or the engine's table, which ${table} writes out.`
  const out = []
  for (const [name, says] of engine) {
    const mine = described.get(name)
    if (mine === undefined) out.push(finding(`the engine sends ${name}, and ${file} lacks it`, fix))
    else if (mine.host)
      out.push(
        finding(`the engine sends ${name}, which ${file} says ${mine.host}'s runtime makes`, fix),
      )
    else if (canonical(mine) !== canonical(says))
      out.push(
        finding(
          `${name} is ${canonical(says)} as the engine sends it, and ${canonical(mine)} in ${file}`,
          fix,
        ),
      )
  }
  for (const [name, { host }] of described)
    if (!host && !engine.has(name))
      out.push(finding(`${file} has ${name}, which the engine does not send`, fix))
  return out
}

/** The elements a caller's function is given that no description says the fields of, less those listed; and a list that is out of date. */
function notDescribed(files, notYet, { plan, task, elements }, read) {
  const finding = (message, suggestion) => ({
    ruleId: 'api/element-not-described',
    file: 'scripts/check-api.mjs',
    message,
    suggestion,
  })
  const now = new Set()
  for (const file of files) {
    const text = read(file)
    // One that is not there is `api/description-differs`.
    if (text === undefined) continue
    const api = JSON.parse(text)
    if (notYet.get(`Python ${api.dialect}`)?.outOfScope) continue
    const described = new Set((api.elements ?? []).map((e) => e.name))
    for (const name of elementsNamed(api))
      if (!described.has(name)) now.add(`${api.dialect} ${name}`)
  }
  const why = elements.length > 0 ? noHome({ plan, task }, read) : undefined
  return [
    ...[...now]
      .filter((name) => !elements.includes(name))
      .map((name) =>
        finding(
          `${name}: a caller's function is given one, and no description says what it holds`,
          "Say its fields in its dialect's description (`elements`), as eess-py's says `Function`'s.",
        ),
      ),
    ...elements
      .filter((name) => !now.has(name))
      .map((name) =>
        finding(
          `UNDESCRIBED names ${name}, which is described now, or given to no function`,
          'Take it out of UNDESCRIBED: the list may only get shorter.',
        ),
      ),
    ...(why
      ? [
          finding(
            `UNDESCRIBED says where ${String(elements.length)} elements are described, and ${why}`,
            'Describe them, or name the open task that does.',
          ),
        ]
      : []),
  ]
}

/** A value as text, its keys in order. */
const canonical = (value) =>
  JSON.stringify(value, (_, v) =>
    v && typeof v === 'object' && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1)))
      : v,
  )

/** The number of steps without a kind, where it is not the one pinned: a new one, or a pin to lower. */
function kindless(descriptions) {
  const now = descriptions.map(counts).reduce((n, c) => n + c.kindless, 0)
  if (now === KINDLESS) return []
  const more = now > KINDLESS
  return [
    {
      ruleId: 'api/steps-without-a-kind',
      file: 'scripts/check-api.mjs',
      message: `${String(now)} steps have no kind, and ${String(KINDLESS)} is the number pinned: ${more ? 'a step is new whose kind the source does not say' : 'fewer than there were'}`,
      suggestion: more
        ? "Add the step's predicate or condition with addPredicate(), addCondition() or dualUse(), or name it in SETUP (scripts/api/extract.mjs) where it sets the rule up; one of eess-md's or eess-gherkin's goes in its engine's tests/step_kinds.rs."
        : `Write KINDLESS = ${String(now)}: the number may only fall.`,
    },
  ]
}

/** The tasks a plan's Progress ticks: `- [x] Task 75.`, `Tasks 77 and 78`, `G. The builders (tasks 75 to 80)`. */
function builtTasks(text) {
  const ticked = /^\s*- \[x\] (?:[A-Z]\. [^(]*\()?tasks? ((?:\d+(?:, | and | to )?)+)/gim
  return new Set(
    [...text.matchAll(ticked)].flatMap(([, tasks]) =>
      [...tasks.matchAll(/(\d+)(?: to (\d+))?/g)].flatMap(([, from, to = from]) =>
        Array.from({ length: Number(to) - Number(from) + 1 }, (_, i) => Number(from) + i),
      ),
    ),
  )
}

/** Why a home `NOT_YET` names is none, or nothing: the plan is there, open, and says what is cited of it. */
function noHome({ plan, task, outOfScope }, read) {
  const text = read(plan)
  if (text === undefined) return `${plan} is not there`
  if (/\/(completed|wont-do)\//.test(plan)) return `${plan} is closed`
  if (task !== undefined) {
    if (!new RegExp(`^\\| *${String(task)} *\\|`, 'm').test(text))
      return `${plan} has no task ${String(task)}`
    return builtTasks(text).has(task) ? `${plan} has built its task ${String(task)}` : undefined
  }
  const [, section = ''] = /^## Out of scope$(.*?)(?=^## )/ms.exec(text) ?? []
  return section.includes(`- ${outOfScope}`)
    ? undefined
    : `${plan}, "Out of scope", does not say ${outOfScope}`
}

/** The dialects a host has no builders for, less those `notYet` names; its stale names, and those with no home. */
function hostsWithout(files, hosts, notYet, read) {
  const dialects = files.map((f) => f.slice(FOLDER.length + 1, -'.json'.length))
  const missing = Object.entries(hosts).flatMap(([host, has]) =>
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
    ...[...notYet]
      .filter(([m]) => missing.includes(m))
      .map(([m, home]) => [m, noHome(home, read)])
      .filter(([, why]) => why)
      .map(([m, why]) => ({
        ruleId: 'api/not-yet-without-a-home',
        file,
        message: `NOT_YET says where ${m} is planned, and ${why}`,
        suggestion: 'Name the open plan that builds it, with its task (ADR-027 clause 1).',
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
  // What a named test holds to its engine, and is not compared here: said, so that a green line does not claim it.
  const heldRecords = descriptions
    .filter((d) => HELD_BY.has(d.dialect))
    .reduce((n, d) => n + (d.elements?.length ?? 0), 0)
  if (UNDESCRIBED.elements.length > 0)
    console.error(
      `  given to a caller's function, and not described yet (task ${String(UNDESCRIBED.task)}): ${UNDESCRIBED.elements.join(' · ')}`,
    )
  console.error(
    `✓ ${NAME} — ${looked} · 0 differences, ${String(sum('kindless'))} steps whose kind only the engine says, ${String(UNDESCRIBED.elements.length)} elements not described yet, ${String(heldRecords)} records left to ${String(HELD_BY.size)} named tests of pytest's (${elapsed})`,
  )
}
