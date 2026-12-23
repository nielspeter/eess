#!/usr/bin/env node
/**
 * The case replay of ADR-027 clause 4 (plan 0686, task 79): each plan the recorded cases hold written back as
 * the rule in a host language, run there, and the plan its builder makes compared with the recorded one. It
 * holds a host's builders to TypeScript's: a step whose argument is dropped, renamed or put elsewhere makes
 * another plan, whatever its types say. Nothing is judged.
 *
 * What is a language's own is its `Language` (`replay-typescript.mjs` is the first): how it writes a call and a
 * value, how it runs what was written, and what it lacks. The cases (`recorded-rules.mjs`) and the comparison are
 * here, once.
 *
 *   node scripts/api/replay.mjs [language] [<case>]     the counts, or one case: its rule and both plans
 *   npm run check:api                                   the gate (`scripts/api/replay.test.mjs`)
 *
 * @typedef {object} Language
 * @property {string} name
 * @property {readonly string[]} dialects the dialects it has builders for.
 * @property {{ undefined?: true, flags?: string, sources?: true }} lacks what its author cannot write and its
 *   builders never send: an argument given as nothing, flags of a pattern (both `recorded-rules.mjs`, `Request`), and
 *   the text of a caller's function, which is then compared by its number and by what it is.
 * @property {[why: string, is: (value: unknown, by: Descriptions) => boolean][]} [unwritable] the plans it leaves
 *   out beside those no author writes in any language, by a value that is such.
 * @property {(threw: string) => string} [refusal] the words a recorded refusal has in it, where the names in them are its own.
 * @property {(chain: object[], by: Descriptions) => string} write a plan's chain as the rule: an expression.
 * @property {(rules: {id: string, corpus?: string, text: string}[], by: Descriptions) => Promise<Map<string, unknown>>} run
 *   each rule run, by its id: the `{ chain }` its builder made, or `{ threw }`, what it was refused with, with `typed` where that is
 *   the language's own words for an argument of another type or name than the call takes; and `asked`, how often its builder asked
 *   the engine of a step meanwhile (`judge` kind `validate`), counted where the requests leave for it. A corpus is a
 *   rule too, with its `corpus` id, by which the others name it (`{ corpus: id }`), in what is written and in what is
 *   made. A caller's function is `{ host, as, … }`, `host` the number it was written with.
 */
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Descriptions } from './plan-values.mjs'
import { isChain, named, recordedRules, staged, valuesOf } from './recorded-rules.mjs'
import { PACKAGES, ROOT, byText } from './recorders.mjs'
import { python } from './replay-python.mjs'
import { typescript } from './replay-typescript.mjs'

export const LANGUAGES = new Map([typescript, python].map((l) => [l.name, l]))

export const descriptions = () =>
  new Descriptions(
    new Map(
      PACKAGES.map(([, dialect]) => [
        dialect,
        JSON.parse(readFileSync(join(ROOT, `native/api/${dialect}.json`), 'utf8')),
      ]),
    ),
  )

/** A plan in one form, whoever wrote it: only what makes the rule, its fields in one order. */
export function canonical(value, { sources: noSources } = {}) {
  const form = (v) => {
    if (Array.isArray(v)) return v.map(form)
    if (typeof v !== 'object' || v === null) return v
    // A question's answer, given as a value: no plan holds what was asked.
    if (v.answered !== undefined) return { answered: v.answered }
    return Object.fromEntries(
      Object.entries(said(v))
        .sort(([a], [b]) => byText(a, b))
        .map(([k, x]) => [k, form(x)]),
    )
  }
  const said = (v) => {
    if (isChain(v))
      return {
        chain: v.chain.map(({ name, from, args = [] }, i) => ({
          name,
          args,
          ...(i ? {} : { from }),
        })),
      }
    if (v.host === undefined) return v
    const { source, members, description = '', ...rest } = v
    return {
      // A plain function has none, which a request writes as an empty one.
      ...(v.as === 'function' && !description ? {} : { description }),
      ...rest,
      ...(noSources ? {} : { source, members }),
    }
  }
  return form(value)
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
export function differenceOf({ chain, threw }, made, { lacks, refusal = (said) => said }) {
  if (made?.chain) {
    const [want, got] = [{ chain }, made].map(
      (plan) => canonical({ chain: plan.chain }, lacks).chain,
    )
    return firstDifference(want, got)
  }
  const why = made?.threw ?? 'it was not run'
  return threw && (made?.typed || why.startsWith(refusal(threw)))
    ? undefined
    : `it made no plan: ${why}`
}

/**
 * How often a builder asks the engine of a step while a plan is written: once for each call of it that the description
 * marks `asked`. Every language is held to it, so all of them refuse the same calls, and none asks what another does not.
 */
export const asksOf = ({ chain }, by) =>
  [...valuesOf({ chain })]
    .filter(isChain)
    .flatMap((value) => [...by.calls(value.chain)])
    .filter(({ callable }) => callable.asked).length

/** Each rule staged and written in `language`, and `read` of them all, while what they stand on is there. */
export async function written(language, rules, by, read) {
  const folder = mkdtempSync(join(tmpdir(), 'api-replay-'))
  try {
    return await read(
      rules.map((rule) => {
        const on = staged(rule, folder)
        return { ...on, text: named(rule.id, () => language.write(on.chain, by)) }
      }),
    )
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

/** Each rule written and run in `language`: the rule with `text`, `made` and `differs`, where and how, or nothing. */
export const replayed = (language, rules, by) =>
  written(language, rules, by, async (texts) => {
    const made = await language.run(texts, by)
    return texts.map((rule) => ({
      ...rule,
      made: made.get(rule.id),
      differs: differenceOf(rule, made.get(rule.id), language),
    }))
  })

/** A dialect's plans in `language`: those replayed (`only` one, with the corpora it names), and how many are left out, by why. */
export async function replayOf(language, dialect, only, by = descriptions()) {
  const recorded = recordedRules(dialect, by, language)
  const one = only === undefined ? undefined : recorded.find((r) => r.id === only)
  if (only !== undefined && !one) return { answers: [], left: new Map() }
  const [left, rules] = [new Map(), []]
  for (const rule of recorded)
    if (one && rule !== one && !(rule.corpus && one.corpora.includes(rule.corpus))) continue
    else if (rule.unwritable) left.set(rule.unwritable, (left.get(rule.unwritable) ?? 0) + 1)
    else rules.push(rule)
  return { answers: await replayed(language, rules, by), left }
}

/**
 * What a dialect lets an author write and no replayed plan has: the calls; the options of those that are replayed;
 * and what is within an option that is. A builder's fault in one of them is not seen, so `not-replayed.json` holds
 * them by name: a call or an option that is new is replayed by a recorded case, or named there.
 */
export function unproved(dialect, answers, by) {
  const [calls, options] = [new Set(), new Set()]
  for (const { chain } of answers)
    for (const value of valuesOf({ chain }))
      if (isChain(value))
        for (const { step, dialect: own, name, callable } of by.calls(value.chain)) {
          if (own === dialect) calls.add(name)
          if (own === dialect)
            for (const option of by.optionsOf(own, callable, step.args ?? []))
              options.add(`${name} ${option}`)
        }
  const all = [...by.callables(dialect)]
  return {
    calls: all.map(({ name }) => name).filter((name) => !calls.has(name)),
    options: all
      .filter(({ name }) => calls.has(name))
      .flatMap(({ name, callable }) =>
        [...by.optionsOf(dialect, callable)].map((o) => `${name} ${o}`),
      )
      .filter((option) => !options.has(option))
      .filter(
        (option) =>
          !option.includes('.', option.indexOf(' ')) ||
          options.has(option.slice(0, option.lastIndexOf('.'))),
      ),
  }
}

/** One line of what was replayed. */
export function summary(language, dialect, { answers, left }) {
  const differ = answers.filter((a) => a.differs).length
  const corpora = answers.filter((a) => a.corpus).length
  const out = [...left].map(([why, n]) => `${n} (${why})`).join(', ') || 'none'
  return `${dialect} in ${language.name}: ${answers.length - corpora} plans and ${corpora} corpora, ${differ} otherwise than recorded; left out: ${out}`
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
