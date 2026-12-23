// The case replay (plan 0686, task 79): each recorded plan written back as its rule in a host language, run,
// and its plan compared with the recorded one (`replay.mjs`), and that comparison shown to see a builder that
// writes another. It needs the build, as `built.test.mjs` does.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { canonical, firstDifference, written } from './replay.mjs'
import { by, holds, isStep } from './replay-law.mjs'
import { UNWRITABLE, recordedRules, valuesOf } from './recorded-rules.mjs'
import { judged, typescript } from './replay-typescript.mjs'

/** How many plans and corpora a dialect's cases hold at least, and how many of them no author writes, by why. */
const RECORDED = new Map([
  [
    'eess-md',
    {
      plans: 1_534,
      corpora: 1_154,
      refused: 35,
      left: {
        "a list of the test's own class, which a plan writes as an empty one": 1,
        'a function that reads what only its test holds, asked as it was written': 1,
        'a predicate asked of an element, which its plan does not hold': 1,
        'a value that is `undefined`, which its refusal names': 1,
        'a corpus the test built by hand': 1,
        'a function of eess that no entry point exports': 3,
        'an object that is no data': 1,
      },
    },
  ],
  ['eess-gherkin', { plans: 14, corpora: 0, refused: 0, left: {} }],
  ['eess-mermaid', { plans: 30, corpora: 0, refused: 0, left: {} }],
  [
    'eess-ts',
    {
      plans: 2_099,
      corpora: 0,
      refused: 0,
      left: {
        'a step the native release took out': 66,
        'a function of eess that no entry point exports': 115,
        'a builder class the test wrote itself': 81,
        'an object that is no data': 4,
      },
    },
  ],
])

holds(typescript, RECORDED)

test('no reason a plan is left out for is stale', () => {
  const why = new Set([...RECORDED.values()].flatMap(({ left }) => Object.keys(left)))
  assert.deepEqual(
    UNWRITABLE.map(([reason]) => reason).filter((reason) => !why.has(reason)),
    [],
  )
})

/**
 * A language without `undefined`, or without the flags that say where a search goes on, is held to the recorded plan
 * less those (`Language.lacks`). That is the same rule only where the engine answers it alike, which is asked here
 * of each such plan of eess-md's, over the corpora of its own case. `i` is planted: without it a rule is another.
 */
test('what a language lacks changes no answer of the engine', async () => {
  const LACKED = [
    ['d, g and y', { flags: 'dgy' }],
    ['undefined', { undefined: true }],
    ['i', { flags: 'i' }],
  ]
  const writable = (lacks) => recordedRules('eess-md', by, { lacks }).filter((r) => !r.unwritable)
  const whole = writable({})
  const asked = LACKED.map(([what, lacks]) => {
    const less = writable(lacks).map((rule, i) => ({ rule, of: whole[i] }))
    const other = less.filter(
      ({ rule, of }) => JSON.stringify(rule.chain) !== JSON.stringify(of.chain),
    )
    return {
      what,
      lacks,
      asked: other.map(({ rule, of }) => ({
        of,
        rule: { ...rule, id: `${rule.id} without ${what}` },
      })),
    }
  })
  const rules = asked.flatMap((a) => a.asked.flatMap(({ rule, of }) => [of, rule]))
  const named = new Set(rules.flatMap((r) => r.corpora))
  const loaded = whole.filter((r) => named.has(r.corpus))
  const answers = await written(typescript, [...new Set([...loaded, ...rules])], by, judged)

  /** An answer as the rule without the flags says it: a rule names its pattern as it was written. */
  const said = ({ id, chain }, flags = '') =>
    [...valuesOf(chain)]
      .filter((v) => v?.regex !== undefined)
      .reduce(
        (text, p) => {
          const [with_, without] = [
            p.flags,
            [...p.flags].filter((f) => !flags.includes(f)).join(''),
          ].map((f) => JSON.stringify(`/${p.regex}/${f}`).slice(1, -1))
          return text.replaceAll(with_, without)
        },
        JSON.stringify(answers.get(id)),
      )
  const found = asked.map(({ what, lacks, asked: pairs }) => {
    const differ = pairs.filter(({ of, rule }) => said(of, lacks.flags) !== said(rule))
    const refused = pairs.filter(({ of }) => answers.get(of.id).refused !== undefined).length
    console.log(
      `without ${what}: ${pairs.length} plans judged twice, ${refused} of them refused, ${differ.length} otherwise`,
    )
    return { what, pairs: pairs.length, refused, differ: differ.map(({ of }) => of.id) }
  })
  const [flags, none, planted] = found
  assert.deepEqual([flags.differ, none.differ], [[], []])
  assert.ok(flags.pairs - flags.refused >= 195 && none.pairs - none.refused >= 104)
  assert.ok(planted.differ.length > 0)
})

test('a plan is compared by what makes the rule', () => {
  const differ = (a, b, lacks) => firstDifference(canonical(a, lacks), canonical(b, lacks))
  const step = (...args) => ({ chain: [{ name: 'docs', from: 'a', args }] })
  // An argument left out is absent, never `null` (ADR-027 clause 4).
  assert.match(differ(step(1), step(1, null)), /^chain\.0\.args\.1: undefined recorded, null made$/)
  assert.match(differ(step({ a: 1 }), step({ a: 1, b: null })), /b: undefined recorded, null made$/)
  assert.match(differ(step(), { chain: [{ name: 'docs', from: 'b', args: [] }] }), /from: "a"/)
  assert.match(differ(step([]), step({})), /args\.0: \[\] recorded, \{\} made$/)
  assert.equal(differ(step({ a: 1, b: 2 }), step({ b: 2, a: 1 })), undefined)
  // A caller's function: by its text, where a language sends one, and always by its number and by what it is.
  const predicate = { host: 0, as: 'predicate', description: 'x', members: { test: '(t) => t' } }
  const { members: _, ...sent } = predicate
  const other = { ...predicate, members: { test: '(t) => !t' } }
  assert.match(differ(step(predicate), step(other)), /members\.test: /)
  assert.equal(differ(step(predicate), step(other), { sources: true }), undefined)
  assert.equal(differ(step(predicate), step(sent), { sources: true }), undefined)
  assert.match(
    differ(step(predicate), step({ ...sent, as: 'condition' }), { sources: true }),
    /as: /,
  )
  assert.match(differ(step(predicate), step({ ...sent, host: 1 }), { sources: true }), /host: /)
})

test('a recorded plan is read as a language writes it', () => {
  const read = (lacks) => recordedRules('eess-md', by, { lacks }).filter((r) => !r.unwritable)
  const values = (rules) => rules.flatMap((r) => [...valuesOf(r.chain)])
  const steps = (rules) => values(rules).filter(isStep)
  const [whole, less] = [read({}), read({ undefined: true, flags: 'dgy' })]
  const none = (rules) => steps(rules).filter((s) => s.args.includes(null)).length
  const flagged = (rules) => values(rules).filter((v) => /[dgy]/.test(v?.flags ?? '')).length
  assert.ok(none(whole) > 0 && flagged(whole) > 0)
  assert.deepEqual([none(less), flagged(less)], [0, 0])
  // A plan only this language cannot write is left out by its own reason.
  const unwritable = [['a box', (v) => v?.name === 'taskItems']]
  const own = recordedRules('eess-md', by, { lacks: {}, unwritable })
  const left = own.filter((r) => r.unwritable === 'a box').map((r) => r.id)
  assert.deepEqual(
    left,
    whole.filter((r) => [...valuesOf(r.chain)].some(unwritable[0][1])).map((r) => r.id),
  )
  assert.ok(left.length > 0)
  // What stops the replay says which case it was.
  const threw = () => {
    throw new Error('no such value')
  }
  const rule = whole.find((r) => !r.corpus)
  return assert.rejects(
    written({ ...typescript, write: threw }, [rule], by, () => undefined),
    new RegExp(`^Error: ${rule.id}: no such value$`),
  )
})
