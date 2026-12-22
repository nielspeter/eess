#!/usr/bin/env node
/**
 * The case replay of ADR-027 clause 4 (plan 0686, task 79): each plan the recorded cases hold written back as
 * the rule in a host language, run there, and the plan its builder makes compared with the recorded one. It
 * holds a host's builders to TypeScript's: a step whose argument is dropped, renamed or put elsewhere makes
 * another plan, whatever its types say. Nothing is judged.
 *
 * What is a language's own is one object (`Language`; `replay-typescript.mjs` is the first): how it writes a
 * call and a value, and how it runs what was written. The cases, which of them no author can write, and the
 * comparison are here, once.
 *
 *   node scripts/api/replay.mjs [language] [<case>]     the counts, or one case: its rule and both plans
 *   npm run check:api                                   the gate (`scripts/api/replay.test.mjs`)
 *
 * @typedef {object} Language
 * @property {string} name
 * @property {readonly string[]} dialects the dialects it has builders for.
 * @property {boolean} sources whether its builders send a caller's function with its text. Where they do not,
 *   a function is compared with a function, and nothing more.
 * @property {(chain: object[], by: Descriptions) => string} write a plan's chain as the rule: an expression.
 * @property {(rules: {id: string, text: string}[], by: Descriptions) => Promise<Map<string, unknown>>} run
 *   each rule run, by its id: the chain its builder made, or `{ threw }`, what it was refused with.
 */
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Descriptions, isOutside } from './plan-values.mjs'
import { PACKAGES, ROOT } from './recorders.mjs'
import { typescript } from './replay-typescript.mjs'

export const LANGUAGES = new Map([[typescript.name, typescript]])

const json = (file) => JSON.parse(readFileSync(join(ROOT, file), 'utf8'))
const isChain = (v) => Array.isArray(v?.chain)

export const descriptions = () =>
  new Descriptions(
    new Map(PACKAGES.map(([, dialect]) => [dialect, json(`native/api/${dialect}.json`)])),
  )

/** Each value of a plan, the plan itself among them. */
function* valuesOf(value) {
  yield value
  if (typeof value !== 'object' || value === null) return
  for (const inner of Object.values(value)) yield* valuesOf(inner)
}

/** What the native release took out, by the name a recorded plan has it under (finding 6072). */
const removed = json('native/conformance/cases/removed-api.json')
const GONE = new Set([...Object.keys(removed.aliases), ...Object.keys(removed.functions)])

/** The recorded cases whose plan does not say what the test gave, each with why. */
const NOT_WHAT_WAS_GIVEN = new Map([
  [
    'code-block-parse#bbb81b3c18ec',
    "a list of the test's own class, which a plan writes as an empty one",
  ],
])

/**
 * Why no author writes a plan, in any language: `[why, whether a value of the plan is such]`. The plan is left
 * out, and counted by the reason. One no recorded plan has is stale (`replay.test.mjs`).
 */
export const UNWRITABLE = [
  ['a builder class the test wrote itself', (v) => v?.handWritten !== undefined],
  [
    'a function of eess that no entry point exports',
    (v) => isChain(v) && isOutside(v.chain[0]) && v.chain[0].handWritten === undefined,
  ],
  [
    'a step the native release took out',
    (v) => isChain(v) && v.chain.some((s) => GONE.has(s.name)),
  ],
  ['an object that is no data', (v) => /^(?:an )?instance of /.test(v?.opaque ?? '')],
]

/**
 * A dialect's recorded plans, each once: `{ id, dialect, chain, threw, unwritable }`. `id` is the case file and
 * the case's key, `threw` what the case was refused with, and `unwritable` why no author writes it.
 */
export function recordedRules(dialect) {
  const folder = `native/conformance/cases/${dialect}`
  const files = readdirSync(join(ROOT, folder)).filter((f) => f.endsWith('.json'))
  const rules = new Map()
  for (const file of files.sort()) {
    const { cases } = json(`${folder}/${file}`)
    // `decided.json` and its like are no case files.
    if (!Array.isArray(cases)) continue
    for (const { key, plan, threw } of cases) {
      const text = JSON.stringify(plan)
      if (rules.has(text)) continue
      const id = `${file.slice(0, -'.json'.length)}#${key}`
      const values = [...valuesOf(plan)]
      const why = UNWRITABLE.find(([, is]) => values.some(is))?.[0] ?? NOT_WHAT_WAS_GIVEN.get(id)
      rules.set(text, { id, dialect, chain: plan.chain, threw, unwritable: why })
    }
  }
  return [...rules.values()]
}

/**
 * A recorded plan as a recorder writes it today: each chain's first function by the entry point that exports
 * it, where the case's own recorder wrote the module it is defined in; `smells`, a namespace and no call, as
 * one given nothing; and a value a call answered as the rule was written as that answer (`answeredBy`).
 */
export function asRecordedToday(value, by, inside = false) {
  if (Array.isArray(value)) return value.map((v) => asRecordedToday(v, by, true))
  if (typeof value !== 'object' || value === null) return value
  if (inside && isChain(value)) {
    const answered = by.answeredBy(value.chain)
    if (answered) return { answered }
  }
  const now = Object.fromEntries(
    Object.entries(value).map(([k, v]) => [k, asRecordedToday(v, by, true)]),
  )
  if (!isChain(value)) return now
  const [head, ...steps] = now.chain
  const from = by.functionOf(head)?.function.plan.from
  return { ...now, chain: [{ args: [], ...head, from }, ...steps] }
}

/**
 * A plan in one form, whoever wrote it: only what makes the rule. What a recorder says beside a call is left
 * out (`constructed`, and `from` on a step), and a caller's function is in one form of the three it is written
 * in: by the cases' recorder, by a builder, and in a request.
 */
export function canonical(value, sources = true) {
  if (Array.isArray(value)) return value.map((v) => canonical(v, sources))
  if (typeof value !== 'object' || value === null) return value
  if (value.opaque === 'function' || value.host !== undefined)
    return { function: sources ? (value.source ?? null) : true }
  if (value.opaque === 'object with functions') {
    const functions = value.members.map((m) => [
      m,
      { opaque: 'function', source: value.sources[m] },
    ])
    // The cases' first recorder wrote the description beside the data, where a builder's plan has it within.
    const { description } = value
    const own = { ...(description === undefined ? {} : { description }), ...value.data }
    return canonical({ ...own, ...Object.fromEntries(functions) }, sources)
  }
  const said = isChain(value)
    ? {
        chain: value.chain.map(({ name, from, args }, i) => ({
          name,
          args,
          ...(i ? {} : { from }),
        })),
      }
    : value
  const fields = Object.entries(said).sort(([a], [b]) => (a < b ? -1 : 1))
  return Object.fromEntries(fields.map(([k, v]) => [k, canonical(v, sources)]))
}

/** Where two canonical plans differ first, or nothing: they do not. An argument left out is not one that is `null`. */
export function firstDifference(want, got, at = '') {
  if (Object.is(want, got)) return undefined
  const both = [want, got]
  if (
    both.some((v) => typeof v !== 'object' || v === null) ||
    Array.isArray(want) !== Array.isArray(got)
  )
    return `${at || 'the plan'}: ${JSON.stringify(want)} recorded, ${JSON.stringify(got)} made`
  for (const key of new Set(both.flatMap((v) => Object.keys(v)))) {
    const inner = firstDifference(want[key], got[key], at ? `${at}.${key}` : key)
    if (inner) return inner
  }
  return undefined
}

/** How a rule's plan differs from the recorded one, or nothing: it is the same, or was refused as the case was. */
function differenceOf({ chain, threw }, made, { sources }, by) {
  if (Array.isArray(made)) {
    const wanted = canonical(asRecordedToday({ chain }, by), sources)
    return firstDifference(wanted.chain, canonical({ chain: made }, sources).chain)
  }
  const why = made?.threw ?? 'it was not run'
  // A case keeps the first 300 characters of what it was refused with, its error's name before them.
  const refused = threw?.slice(threw.indexOf(': ') + 2)
  return refused && why.startsWith(refused) ? undefined : `it made no plan: ${why}`
}

/** Each rule written and run in `language`: the rule with `text`, `made` and `differs`, where and how, or nothing. */
export async function replayed(language, rules, by = descriptions()) {
  const written = rules.map((rule) => ({ ...rule, text: language.write(rule.chain, by) }))
  const made = await language.run(written, by)
  return written.map((rule) => ({
    ...rule,
    made: made.get(rule.id),
    differs: differenceOf(rule, made.get(rule.id), language, by),
  }))
}

/** A dialect's plans in `language`: those replayed, and how many are left out, by why. */
export async function replayOf(language, dialect, only) {
  const [left, rules] = [new Map(), []]
  for (const rule of recordedRules(dialect).filter((r) => only === undefined || r.id === only))
    if (rule.unwritable) left.set(rule.unwritable, (left.get(rule.unwritable) ?? 0) + 1)
    else rules.push(rule)
  return { answers: await replayed(language, rules), left }
}

/** One line of what was replayed. */
export function summary(language, dialect, { answers, left }) {
  const differ = answers.filter((a) => a.differs).length
  const out = [...left].map(([why, n]) => `${n} (${why})`).join(', ') || 'none'
  return `${dialect} in ${language.name}: ${answers.length} plans, ${differ} otherwise than recorded; left out: ${out}`
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [name = typescript.name, only] = process.argv.slice(2)
  const language = LANGUAGES.get(name)
  if (!language)
    throw new Error(`no emitter for ${name}: there is ${[...LANGUAGES.keys()].join(', ')}`)
  for (const dialect of language.dialects) {
    const replay = await replayOf(language, dialect, only)
    if (only !== undefined && replay.answers.length === 0) continue
    for (const { id, text, chain, made, differs } of replay.answers)
      if (only !== undefined)
        console.log(
          `${text}\n\nrecorded: ${JSON.stringify(chain)}\nmade:     ${JSON.stringify(made)}\n`,
        )
      else if (differs) console.error(`${id}: ${differs.slice(0, 400)}\n    ${text.slice(0, 400)}`)
    console.log(summary(language, dialect, replay))
    if (replay.answers.some((a) => a.differs)) process.exitCode = 1
  }
}
