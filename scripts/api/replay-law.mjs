/**
 * What the case replay holds a host language to (ADR-027 clause 4; plan 0686, tasks 79 and 82), as the tests of one:
 * each recorded plan written back as its rule and run makes the plan again, and each fault a builder can have, planted
 * in what it made, is seen. `replay.test.mjs` holds TypeScript to it, `replay-python.test.mjs` Python.
 */
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { asksOf, descriptions, differenceOf, replayOf, summary, unproved } from './replay.mjs'
import { valuesOf } from './recorded-rules.mjs'

export const by = descriptions()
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
export const isStep = (v) => typeof v?.name === 'string' && Array.isArray(v.args)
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

/**
 * The tests of one language, by how many plans and corpora of each dialect's cases it replays at least, and how many it
 * leaves out, by why: `{ plans, corpora, left, refused, typed }`, `refused` how many it refuses as they are written, and
 * `typed` how many of those in words of its own. A rule that is made though its case was refused has the recorded plan
 * all the same, for most cases were refused as they were judged: only the number says that one is no longer refused.
 */
export function holds(language, recorded) {
  const planted = new Map(PLANTED.map(([what]) => [what, 0]))
  const every = []
  for (const dialect of language.dialects)
    test(`each plan recorded of ${dialect} is the one its rule makes in ${language.name}`, async () => {
      const replay = await replayOf(language, dialect, undefined, by)
      console.log(summary(language, dialect, replay))
      const { plans, corpora, left, refused, typed = 0 } = recorded.get(dialect)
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
      const threw = replay.answers.filter((a) => a.made?.threw !== undefined).map((a) => a.id)
      assert.equal(threw.length, refused, threw.join('\n'))
      // These are not held to the recorded words, so a rule more among them is read before the number is raised.
      const own = replay.answers.filter((a) => a.made?.typed).map((a) => `${a.id}: ${a.made.threw}`)
      assert.equal(own.length, typed, own.join('\n'))
      every.push(...replay.answers)
      // One asked too little takes a call that another language refuses, and one too much costs a parse of the plan each time.
      const asks = replay.answers.filter((a) => !a.made?.typed)
      assert.deepEqual(
        asks
          .filter((a) => a.made.asked !== asksOf(a, by))
          .map((a) => `${a.id}: asked ${a.made.asked} times, not ${asksOf(a, by)}\n    ${a.text}`),
        [],
      )
      const marked = [...by.callables(dialect)].filter(({ callable }) => callable.asked).length
      assert.equal(
        asks.some((a) => a.made.asked > 0),
        marked > 0,
        `${marked} calls are asked of`,
      )
      // A fault of a builder's in one of these is not seen: a recorded case for it, or its name here.
      assert.deepEqual(unproved(dialect, replay.answers, by), NOT_REPLAYED[language.name][dialect])

      const unseen = []
      for (const [what, plant] of PLANTED)
        for (const answer of replay.answers.filter((a) => a.made?.chain)) {
          const chain = plant(answer.made.chain)
          if (JSON.stringify(chain) === JSON.stringify(answer.made.chain)) continue
          planted.set(what, planted.get(what) + 1)
          if (!differenceOf(answer, { chain }, language))
            unseen.push(`${what}: ${answer.id}\n    ${answer.text}`)
        }
      assert.deepEqual(unseen, [])
    })
  // The kernel records no plans of its own: its calls stand in the dialects', so all of theirs are asked.
  test(`what no plan has of the kernel's is listed for ${language.name}`, () =>
    assert.deepEqual(unproved('kernel', every, by), NOT_REPLAYED[language.name].kernel))
  test(`each fault was planted in ${language.name}`, () => {
    assert.deepEqual(
      [...planted].filter(([, n]) => n === 0),
      [],
    )
  })
}
