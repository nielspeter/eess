// The case replay (plan 0686, task 79): each recorded plan written back as its rule in a host language, run,
// and its plan compared with the recorded one (`replay.mjs`), and that comparison shown to see a rule that is
// not the plan's. It needs the build, as `built.test.mjs` does.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  LANGUAGES,
  UNWRITABLE,
  canonical,
  descriptions,
  firstDifference,
  recordedRules,
  replayOf,
  replayed,
  summary,
} from './replay.mjs'
import { typescript } from './replay-typescript.mjs'

/** How many plans a dialect's cases hold at least, and how many of them no author writes, by why (`UNWRITABLE`). */
const RECORDED = new Map([
  [
    'eess-md',
    {
      plans: 1_272,
      left: { "a list of the test's own class, which a plan writes as an empty one": 1 },
    },
  ],
  [
    'eess-ts',
    {
      plans: 1_857,
      left: {
        'a step the native release took out': 66,
        'a function of eess that no entry point exports': 117,
        'a builder class the test wrote itself': 81,
        'an object that is no data': 4,
      },
    },
  ],
])

for (const language of LANGUAGES.values())
  for (const dialect of language.dialects)
    test(`each plan recorded of ${dialect} is the one its rule makes in ${language.name}`, async () => {
      const replay = await replayOf(language, dialect)
      console.log(summary(language, dialect, replay))
      const { plans, left } = RECORDED.get(dialect)
      assert.deepEqual(
        replay.answers.filter((a) => a.differs).map((a) => `${a.id}: ${a.differs}\n    ${a.text}`),
        [],
      )
      assert.ok(replay.answers.length >= plans, `${replay.answers.length} plans replayed`)
      assert.deepEqual(Object.fromEntries(replay.left), left)
    })

test('no reason a plan is left out for is stale', () => {
  const why = new Set([...RECORDED.values()].flatMap(({ left }) => Object.keys(left)))
  assert.deepEqual(
    UNWRITABLE.map(([reason]) => reason).filter((reason) => !why.has(reason)),
    [],
  )
})

/** What a builder can do wrong, planted in the rule's text: the plan it makes is the one such a builder would. */
const PLANTED = [
  ['an argument dropped', /(\.haveSection\((?:"[^"]*"|\/[^/]*\/\w*)), \{[^{}]*\}\)/, '$1)'],
  ['an option by another name', /\{ depth: /, '{ level: '],
  ["a pattern's flags dropped", /(\/\^[^/\n]*\/)i\b/, '$1'],
  ['a step left out', /\.expectEmpty\(\)/, ''],
  ['a step that is another', /\.areOpen\(\)/, '.areChecked()'],
  ['a text that is another', /\.resideInFolder\("/, '$&x'],
  ["a caller's function that is another", /=> t\.state === /, '=> t.state !== '],
]

test('a rule that is not the plan its case recorded is seen', async () => {
  const by = descriptions()
  const rules = recordedRules('eess-md').filter((r) => !r.unwritable)
  for (const [what, from, to] of PLANTED) {
    const write = (chain) => typescript.write(chain, by).replace(from, to)
    const planted = rules.filter(({ chain }) => write(chain) !== typescript.write(chain, by))
    assert.ok(planted.length > 0, `${what}: planted in no rule`)
    const answers = await replayed({ ...typescript, write }, planted, by)
    assert.deepEqual(
      answers.filter((a) => !a.differs).map((a) => `${what}: ${a.id}: not seen\n    ${a.text}`),
      [],
    )
  }
})

test('a plan is compared by what makes the rule', () => {
  const differ = (a, b, sources) => firstDifference(canonical(a, sources), canonical(b, sources))
  const step = (...args) => ({ chain: [{ name: 'docs', from: 'a', args }] })
  // An argument left out is absent, never `null` (ADR-027 clause 4).
  assert.match(differ(step(1), step(1, null)), /^chain\.0\.args\.1: undefined recorded, null made$/)
  assert.match(differ(step({ a: 1 }), step({ a: 1, b: null })), /b: undefined recorded, null made$/)
  assert.match(differ(step(), { chain: [{ name: 'docs', from: 'b', args: [] }] }), /from: "a"/)
  assert.match(differ(step([]), step({})), /args\.0: \[\] recorded, \{\} made$/)
  assert.equal(differ(step({ a: 1, b: 2 }), step({ b: 2, a: 1 })), undefined)
  // A caller's function, as the cases' recorder, a builder and a request write it.
  const source = '(t) => t'
  const written = { opaque: 'object with functions', members: ['test'], sources: { test: source } }
  const forms = [
    { ...written, description: 'x' },
    { ...written, data: { description: 'x' } },
    { description: 'x', test: { host: 0, as: 'function', source } },
  ]
  for (const form of forms) assert.equal(differ(step(forms[0]), step(form)), undefined)
  const other = { ...forms[1], sources: { test: '(t) => !t' } }
  assert.match(differ(step(forms[1]), step(other)), /test\.function: /)
  assert.equal(differ(step(forms[1]), step(other), false), undefined)
  assert.match(differ(step(forms[1]), step({ description: 'x' }), false), /test: /)
})
