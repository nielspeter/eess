// What `check:api` cannot see by comparing the extractor with itself (plan 0686, tasks 75 and 76): the
// extractor's own words are the kernel's, and every recorded plan is one the descriptions let an author
// write, each name described and each argument of its parameter's words. The gate itself is
// `scripts/check-api.mjs`; its defects are shown red by `scripts/nonvacuity/bad-api.mjs`.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { snake } from './emit-python.mjs'
import { SHARED_KINDS } from './extract.mjs'
import { Descriptions, isOutside, unwritten } from './plan-values.mjs'
import { WRITTEN_BY_HAND } from './vocabulary.mjs'
import { PACKAGES, ROOT } from './recorders.mjs'

const json = (file) => JSON.parse(readFileSync(join(ROOT, file), 'utf8'))

test("a description's names in Python's spelling", () => {
  assert.equal(snake('doNotResideIn'), 'do_not_reside_in')
  assert.equal(snake('haveAReason'), 'have_a_reason')
  assert.equal(snake('exceptHandlers'), 'except_handlers')
  assert.equal(snake('and'), 'and_')
  assert.equal(snake('expectNonEmpty'), 'expect_non_empty')
})

test('the steps every builder shares are the ones the kernel reads', () => {
  const source = readFileSync(
    join(ROOT, 'native/crates/eess-kernel-native/src/recorded_rule.rs'),
    'utf8',
  )
  const body = source.slice(source.indexOf('pub fn read_rule_steps'))
  const arms = body.slice(body.indexOf('match name {'), body.indexOf('other => rule.steps.push'))
  const read = [...arms.matchAll(/^\s*((?:"\w+"(?:\s*\|\s*)?)+)\s*=>/gm)].flatMap((m) =>
    [...m[1].matchAll(/"(\w+)"/g)].map((n) => n[1]),
  )
  assert.deepEqual(read.sort(), Object.keys(SHARED_KINDS).sort())
})

test('every class and option shape a description refers to is described', () => {
  const apis = new Map(
    readdirSync(join(ROOT, 'native/api'))
      .filter((f) => !f.endsWith('.schema.json'))
      .map((f) => json(`native/api/${f}`))
      .map((api) => [api.dialect, api]),
  )
  const missing = []
  let references = 0
  for (const [dialect, api] of apis) {
    const has = (list, name) => list.some((x) => x.name === name)
    const refer = (v) => {
      if (typeof v !== 'object' || v === null) return
      const classes = [...(v.class ? [v.class] : []), ...(v.methods ? (v.extends ?? []) : [])]
      for (const c of classes.filter((c) => c.described !== false)) {
        references++
        if (!has(apis.get(c.dialect ?? dialect)?.classes ?? [], c.name))
          missing.push(`${dialect}: the class ${c.name}`)
      }
      if (typeof v.options === 'string') {
        references++
        if (!has(api.options, v.options)) missing.push(`${dialect}: the option shape ${v.options}`)
      }
      for (const inner of Object.values(v)) refer(inner)
    }
    refer([api.classes, api.functions, api.options])
  }
  assert.ok(references > 100, `${references} references read`)
  assert.deepEqual(missing, [])
})

/** The recorded cases' files, eess-py's aside: its plans are held to its description by its own tests. */
function recordedFiles(folder = join(ROOT, 'native/conformance/cases')) {
  return readdirSync(folder, { withFileTypes: true }).flatMap((e) => {
    const path = join(folder, e.name)
    if (e.isDirectory()) return e.name.startsWith('py-') ? [] : recordedFiles(path)
    return e.name.endsWith('.json') ? [path] : []
  })
}

/** Every chain of steps a recorded value holds, at any depth. */
function chainsIn(value) {
  const out = []
  const left = [value]
  while (left.length) {
    const v = left.pop()
    if (typeof v !== 'object' || v === null) continue
    if (
      Array.isArray(v.chain) &&
      v.chain.length > 0 &&
      v.chain.every((s) => typeof s?.name === 'string')
    )
      out.push(v.chain)
    for (const inner of Object.values(v)) left.push(inner)
  }
  return out
}

/** What a case records on purpose: a value the description's types do not have, refused at the call. */
const REFUSED = 'refused at the call, which is what the case records'
/** Every recorded chain a description does not let an author write, `<step>: <why>`, and why that is right. */
const NOT_AS_DESCRIBED = new Map([
  ['honestyAtClose(): options: marks: none of done, open, unjudged', REFUSED],
  ['taskItems(): options: marks: none of done, open, unjudged', REFUSED],
  ['parseCodeBlocks(): options: parser: canaries: no list', REFUSED],
  [
    'parseCodeBlocks(): options: language is not given',
    'an options object that throws when it is read',
  ],
  [
    'DocsRuleBuilder.agreeWithFolder(): options: direction: none of both, left-to-right, right-to-left',
    REFUSED,
  ],
  ['DocsRuleBuilder.that(): 1 arguments, of 0', 'an argument the step does not read'],
  ['fields(): options: region: none of header, nor no options', REFUSED],
  ['fields(): options: region: none of header, nor depth: no number', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: foreign: no pattern', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: foreign is not given', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: target is not given', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: key is not given', REFUSED],
  ['MentionRuleBuilder.beLinked(): options: fix: records is not given', REFUSED],
  ['SectionRuleBuilder.haveTable(): options: an option section, which it does not have', REFUSED],
  [
    'MentionRuleBuilder.satisfy(): custom: no Condition, nor an option test, which it does not have, nor no Predicate, nor an option docMembership, which it does not have',
    "a copy of a predicate eess made, with a member of eess's own",
  ],
  [
    'havePropertyNamed(): 2 arguments, of 1',
    "stock's export of this name was the condition, `conditionHavePropertyNamed` now",
  ],
  [
    'codeBlocks(): parsed: no ParsedCodeBlocks',
    'the parsed blocks written out by the case, not made by parseCodeBlocks()',
  ],
  ['generateBaseline(): violations: no list', 'a receipt, which is a list of violations'],
  [
    'inDocuments()….test(): no step of what it makes',
    "a predicate's own method, called by the recorded test",
  ],
])

test('a recorded plan is one its description lets an author write', () => {
  const descriptions = new Descriptions(
    new Map(PACKAGES.map(([, dialect]) => [dialect, json(`native/api/${dialect}.json`)])),
  )
  // What the native release took out (finding 6072), its recorded cases retired by name.
  const removed = json('native/conformance/cases/removed-api.json')
  const gone = new Set([...Object.keys(removed.aliases), ...Object.keys(removed.functions)])
  const differs = new Map()
  let plans = 0
  for (const file of recordedFiles()) {
    for (const chain of chainsIn(JSON.parse(readFileSync(file, 'utf8')))) {
      if (isOutside(chain[0]) || chain.some((s) => gone.has(s.name))) continue
      plans++
      for (const { step, why } of unwritten(descriptions, chain))
        differs.set(`${step}: ${why}`, file.slice(ROOT.length + 1))
    }
  }
  assert.ok(
    plans > 13_000,
    `${plans} recorded plans read: the cases are not where this test reads them`,
  )
  assert.deepEqual(
    [...differs].filter(([what]) => !NOT_AS_DESCRIBED.has(what)),
    [],
  )
  assert.deepEqual(
    [...NOT_AS_DESCRIBED.keys()].filter((what) => !differs.has(what)),
    [],
    'stale',
  )
  assert.deepEqual(
    [...descriptions.byHand].sort(),
    [...WRITTEN_BY_HAND].filter(([, inAPlan]) => inAPlan).map(([name]) => name),
    'the types an author writes out',
  )
})
