// What `check:api` cannot see by comparing the extractor with itself (plan 0686, tasks 75 and 76): the
// extractor's own words are the kernel's, and it sees every name a recorded plan holds. The gate itself is
// `scripts/check-api.mjs`; its defects are shown red by `scripts/nonvacuity/bad-api.mjs`.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { snake } from './emit-python.mjs'
import { RECORDED_INSIDE, SHARED_KINDS } from './extract.mjs'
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

/** A chain no builder of eess's starts: a builder class the recorded test wrote itself. */
const ofATestsOwn = ([head]) =>
  head.name.startsWith('new ') || head.name === '(built outside the recorder)'

/** A predicate's own method, called by a recorded test on what `inDocuments()` made: no step of a builder. */
const PREDICATES_OWN = new Set(['test'])

test('every name a recorded plan holds is a described function or step', () => {
  const functions = new Set()
  const steps = new Set()
  for (const [, dialect] of PACKAGES) {
    const api = json(`native/api/${dialect}.json`)
    for (const f of api.functions) {
      functions.add(f.name).add(f.plan?.name)
      for (const m of f.members ?? []) steps.add(m.name)
    }
    for (const c of api.classes) for (const m of c.methods) steps.add(m.name)
  }
  // What the native release took out (finding 6072), its recorded cases retired by name.
  const removed = json('native/conformance/cases/removed-api.json')
  const gone = new Set([...Object.keys(removed.aliases), ...Object.keys(removed.functions)])
  const inside = new Set([...RECORDED_INSIDE.keys()].map((k) => k.split(' ')[1]))
  const unknown = new Set()
  let plans = 0
  for (const file of recordedFiles()) {
    for (const chain of chainsIn(JSON.parse(readFileSync(file, 'utf8')))) {
      if (ofATestsOwn(chain)) continue
      plans++
      const [head, ...rest] = chain
      // `internal:<module>`: a function of eess's recorded from its own module, that no entry point exports.
      const exported = !head.from?.startsWith('internal:')
      if (exported && !functions.has(head.name) && !gone.has(head.name) && !inside.has(head.name))
        unknown.add(`${head.name}() from ${head.from}, in ${file.slice(ROOT.length + 1)}`)
      for (const s of rest)
        if (!steps.has(s.name) && !gone.has(s.name) && !PREDICATES_OWN.has(s.name))
          unknown.add(`.${s.name}() after ${head.name}(), in ${file.slice(ROOT.length + 1)}`)
    }
  }
  assert.ok(
    plans > 13_000,
    `${plans} recorded plans read: the cases are not where this test reads them`,
  )
  assert.deepEqual([...unknown], [])
})
