// The case replay (plan 0686, task 79): each recorded plan written back as its rule in a host language, run,
// and its plan compared with the recorded one (`replay.mjs`), and that comparison shown to see a builder that
// writes another. It needs the build, as `built.test.mjs` does.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import {
  LANGUAGES,
  canonical,
  descriptions,
  differenceOf,
  firstDifference,
  replayOf,
  summary,
  unproved,
  written,
} from './replay.mjs'
import { UNWRITABLE, recordedRules, valuesOf } from './recorded-rules.mjs'
import { judged, typescript } from './replay-typescript.mjs'

/** How many plans and corpora a dialect's cases hold at least, and how many of them no author writes, by why. */
const RECORDED = new Map([
  [
    'eess-md',
    {
      plans: 1_534,
      corpora: 1_154,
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
  [
    'eess-ts',
    {
      plans: 2_099,
      corpora: 0,
      left: {
        'a step the native release took out': 66,
        'a function of eess that no entry point exports': 115,
        'a builder class the test wrote itself': 81,
        'an object that is no data': 4,
      },
    },
  ],
])

const by = descriptions()
/** What an author can write in a language and no replayed plan has, by the language and the dialect. */
const NOT_REPLAYED = JSON.parse(readFileSync(new URL('not-replayed.json', import.meta.url), 'utf8'))

// ─── What a builder can do wrong, planted in the plan it made, so that every language's own is seen ─────────

/** A plan with `change` made of each value in it, the value's own values first. */
const changed = (value, change) => {
  if (typeof value !== 'object' || value === null) return change(value)
  const inner = Object.entries(value).map(([k, v]) => [k, changed(v, change)])
  return change(Array.isArray(value) ? inner.map(([, v]) => v) : Object.fromEntries(inner))
}
const each = (is, to) => (chain) => changed(chain, (v) => (is(v) ? to(v) : v))
const isStep = (v) => typeof v?.name === 'string' && Array.isArray(v.args)
const inStep = (is, to) =>
  each(
    (v) => isStep(v) && is(v.args),
    (v) => ({ ...v, args: to(v.args) }),
  )
const isData = (v) =>
  Object(v) === v &&
  !Array.isArray(v) &&
  !isStep(v) &&
  !['chain', 'host', 'regex', 'corpus', 'answered'].some((k) => k in v)
const functions = (chain) => [...valuesOf(chain)].filter((v) => v?.host !== undefined).length

const PLANTED = [
  [
    'an argument dropped',
    inStep(
      (a) => a.length > 0,
      (a) => a.slice(0, -1),
    ),
  ],
  [
    'an argument that was not given, sent as `null`',
    inStep(
      () => true,
      (a) => [...a, null],
    ),
  ],
  [
    'options that were not given, sent as `{}`',
    inStep(
      () => true,
      (a) => [...a, {}],
    ),
  ],
  [
    'an option by another name',
    each(
      (v) => isData(v) && Object.keys(v).length > 0,
      (v) => Object.fromEntries(Object.entries(v).map(([k, x], i) => [i ? k : `${k}s`, x])),
    ),
  ],
  [
    'a flag that is not the pattern’s',
    each(
      (v) => v?.regex !== undefined,
      (v) => ({ ...v, flags: `${v.flags}m` }),
    ),
  ],
  [
    'a pattern that is another',
    each(
      (v) => v?.regex !== undefined,
      (v) => ({ ...v, regex: `${v.regex}?` }),
    ),
  ],
  [
    'a text that is another',
    inStep(
      (a) => typeof a[0] === 'string',
      ([t, ...a]) => [`${t}x`, ...a],
    ),
  ],
  ['a number sent as a text', each((v) => typeof v === 'number', String)],
  [
    'the last of a list left out',
    inStep(
      (a) => a.some((x) => x?.length),
      (a) => a.map((x) => (x?.length ? x.slice(0, -1) : x)),
    ),
  ],
  ['a step left out', (chain) => (chain.length > 1 ? chain.slice(0, -1) : chain)],
  [
    'a step sent twice',
    (chain) => [...chain.slice(0, 1), ...chain.slice(1).flatMap((s) => [s, s])],
  ],
  [
    'two steps in the other order',
    ([head, ...steps]) => [head, ...steps.slice(1), ...steps.slice(0, 1)],
  ],
  [
    'a step by another name',
    ([head, ...steps]) => [head, ...steps.map((s) => ({ ...s, name: `${s.name}s` }))],
  ],
  [
    'a head from another entry point',
    ([head, ...steps]) => [{ ...head, from: `${head.from}/x` }, ...steps],
  ],
  [
    'a corpus that is another',
    each(
      (v) => typeof v?.corpus === 'string',
      () => ({ corpus: 'another' }),
    ),
  ],
  [
    "a caller's function that is another",
    each(
      (v) => v?.host !== undefined,
      (v) => ({ ...v, host: v.host + 100 }),
    ),
  ],
  [
    "a caller's functions in each other's place",
    (chain) => {
      const last = functions(chain) - 1
      return last > 0
        ? each(
            (v) => v?.host !== undefined,
            (v) => ({ ...v, host: last - v.host }),
          )(chain)
        : chain
    },
  ],
  [
    "a caller's function sent as what it is not",
    each(
      (v) => v?.as !== undefined,
      (v) => ({ ...v, as: 'other' }),
    ),
  ],
  [
    'a predicate or a condition without its description',
    each(
      (v) => v?.description && v.host !== undefined,
      ({ description: _, ...v }) => v,
    ),
  ],
]

for (const language of LANGUAGES.values()) {
  const planted = new Map(PLANTED.map(([what]) => [what, 0]))
  for (const dialect of language.dialects)
    test(`each plan recorded of ${dialect} is the one its rule makes in ${language.name}`, async () => {
      const replay = await replayOf(language, dialect, undefined, by)
      console.log(summary(language, dialect, replay))
      const { plans, corpora, left } = RECORDED.get(dialect)
      assert.deepEqual(
        replay.answers.filter((a) => a.differs).map((a) => `${a.id}: ${a.differs}\n    ${a.text}`),
        [],
      )
      const loaded = replay.answers.filter((a) => a.corpus).length
      assert.ok(
        replay.answers.length - loaded >= plans,
        `${replay.answers.length - loaded} plans replayed`,
      )
      assert.ok(loaded >= corpora, `${loaded} corpora replayed`)
      assert.deepEqual(Object.fromEntries(replay.left), left)
      // A fault of a builder's in one of these is not seen: a recorded case for it, or its name here.
      assert.deepEqual(unproved(dialect, replay.answers, by), NOT_REPLAYED[language.name][dialect])

      const unseen = []
      for (const [what, plant] of PLANTED)
        for (const answer of replay.answers.filter((a) => Array.isArray(a.made))) {
          const made = plant(answer.made)
          if (JSON.stringify(made) === JSON.stringify(answer.made)) continue
          planted.set(what, planted.get(what) + 1)
          if (!differenceOf(answer, made, language))
            unseen.push(`${what}: ${answer.id}\n    ${answer.text}`)
        }
      assert.deepEqual(unseen, [])
    })
  test(`each fault was planted in ${language.name}`, () => {
    assert.deepEqual(
      [...planted].filter(([, n]) => n === 0),
      [],
    )
  })
}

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
    ['g and y', { flags: 'gy' }],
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
  const [whole, less] = [read({}), read({ undefined: true, flags: 'gy' })]
  const none = (rules) => steps(rules).filter((s) => s.args.includes(null)).length
  const flagged = (rules) => values(rules).filter((v) => /[gy]/.test(v?.flags ?? '')).length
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
