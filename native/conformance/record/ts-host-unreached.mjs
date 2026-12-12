// Calls whose inputs are the caller's own functions and objects, for the kernel's paths eess's own
// tests do not reach (finding 5954): a correspondence checked one way or by a direction it does not
// name, a rule builder written outside eess whose selector fault or emptiness declaration decides,
// and each of those where a function the caller wrote throws. Each scenario is made here of a built
// eess-ts package, as `record/ts-host-scenarios.mjs`' are (`packageAt`, whose `core` is the
// package's `@nielspeter/eess`): stock eess's answer is recorded into
// `cases/host/eess-ts-unreached.json` (schema `eess-host-cases/1`) and the native package's is
// compared with it by `replay/ts-host-cases.mjs`. What a scenario writes on stdout and stderr and
// what it throws are part of its answer. Run with the working directory `<eess>/packages/ts`.
//
//   node proto/conformance/record/ts-host-unreached.mjs      record (EESS_ROOT, default eess-main/, clean)
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { packageAt } from './ts-host-scenarios.mjs'

export { packageAt }

/** `fn()`'s value, what it wrote on stdout and stderr, and what it threw (`{ name, message }`), as data. */
async function answered(fn) {
  const written = { stdout: [], stderr: [] }
  const writes = { stdout: process.stdout.write, stderr: process.stderr.write }
  for (const s of ['stdout', 'stderr']) {
    process[s].write = (chunk) => {
      written[s].push(String(chunk))
      return true
    }
  }
  let value
  let threw
  try {
    value = await fn()
  } catch (error) {
    threw = { name: error?.name, message: error?.message }
  } finally {
    for (const s of ['stdout', 'stderr']) process[s].write = writes[s]
  }
  return JSON.parse(JSON.stringify({ value, stdout: written.stdout.join(''), stderr: written.stderr.join(''), threw }))
}

/** The caller's own error, named by where it was thrown. */
const boom = (where) => () => {
  throw new Error(`the caller's own error: ${where}`)
}

/** A finding as data: its own keys, in order, and its fields. */
const keyed = (found) => [...found].map((v) => ({ keys: Object.keys(v), ...v }))

/** A side of a correspondence over `names`, each element identified by its name, or by `identify`. */
const side = (label, names, identify) => ({
  label,
  elements: names.map((n) => ({ n })),
  identify: identify ?? ((e) => ({ name: e.n, file: `src/${label.toLowerCase()}.ts`, line: names.indexOf(e.n) + 1 })),
})

/** Routes `a`, `b`, `d` against handlers `b`, `c`, `c`: one matched, unmatched on each side, one key twice. */
const routes = (core, extra = {}) =>
  core.correspondence({ left: side('Route', ['a', 'b', 'd']), right: side('Handler', ['b', 'c', 'c']), ...extra }).rule({ id: 'routes/handled' })

/** A rule builder written outside eess over `names`, its predicate admitting all, its condition flagging each. */
function builder(core, names, own = {}) {
  class Mine extends core.RuleBuilder {
    getElements() {
      return names.map((name) => ({ name, file: `src/${name}.ts`, line: 1 }))
    }
  }
  for (const [k, v] of Object.entries(own)) Mine.prototype[k] = v
  return new Mine()
    .that()
    .satisfy({ description: 'are elements', test: () => true })
    .should()
    .satisfy({
      description: 'be flagged',
      evaluate: (els, ctx) => els.map((e) => ({ rule: ctx.rule, element: e.name, file: e.file, line: e.line, message: 'flagged' })),
    })
}

/** A builder over one element whose condition's finding has `own` in place of its members. */
function heldBuilder(core, own) {
  class Held extends core.RuleBuilder {
    getElements() {
      return [{ name: 'a', file: 'src/a.ts', line: 1 }]
    }
  }
  return new Held()
    .that()
    .satisfy({ description: 'are elements', test: () => true })
    .should()
    .satisfy({
      description: 'be flagged',
      evaluate: (els, ctx) => els.map((e) => ({ rule: ctx.rule, element: e.name, file: e.file, line: e.line, message: 'flagged', ...own })),
    })
}

export const scenarios = {
  /** `beComplete({ direction: 'right-to-left' })`: only the right side checked and counted. */
  'correspondence-complete-right-to-left': ({ core }) => keyed(routes(core).beComplete({ direction: 'right-to-left' }).violations()),

  /** A direction `completeness` does not name reads as both, as stock compares it to the two one-way names only. */
  'correspondence-complete-by-a-direction-it-does-not-name': ({ core }) => keyed(routes(core).beComplete({ direction: 'sideways' }).violations()),

  /** Both ways, then right to left again: the sides are matched once, each check counted. */
  'correspondence-checked-both-ways-then-right-to-left': ({ core }) =>
    keyed(routes(core).beComplete().beComplete({ direction: 'right-to-left' }).violations()),

  /** A suggestion for each unmatched element of the right side only. */
  'correspondence-suggests-for-the-right-side': ({ core }) =>
    keyed(routes(core, { suggest: { right: (e) => `add a route for ${e.n}` } }).beComplete({ direction: 'right-to-left' }).violations()),

  /** `identify()` that throws, asked of the first unmatched element: the terminal throws it. */
  'correspondence-whose-identify-throws': ({ core }) => {
    const left = side('Route', ['a', 'b'], boom('identify'))
    return keyed(core.correspondence({ left, right: side('Handler', ['b']), keyBy: (e) => e.n }).beComplete().violations())
  },

  /** A key function that throws: the terminal throws it before anything is matched. */
  'correspondence-whose-key-throws': ({ core }) =>
    keyed(core.correspondence({ left: side('Route', ['a']), right: side('Handler', ['a']), keyBy: boom('keyBy') }).beComplete().violations()),

  /** `matchBy` that throws at its first pair. */
  'correspondence-whose-matchBy-throws': ({ core }) =>
    keyed(core.correspondence({ left: side('Route', ['a']), right: side('Handler', ['a']), matchBy: boom('matchBy') }).beComplete().violations()),

  /** A suggestion function that throws, asked of an unmatched element. */
  'correspondence-whose-suggest-throws': ({ core }) =>
    keyed(routes(core, { suggest: { left: boom('suggest') } }).beComplete().violations()),

  /** `preserveRelations()` whose relation function throws. */
  'correspondence-whose-relation-throws': ({ core }) =>
    keyed(
      core
        .correspondence({ left: side('Route', ['a']), right: side('Handler', ['a']) })
        .preserveRelations({ left: boom('relations'), right: () => [] })
        .violations(),
    ),

  /** A builder whose selection is empty and whose own selector fault is named: the fault is the finding. */
  'builder-with-its-own-selector-fault': ({ core }) =>
    keyed(
      builder(core, [], {
        assertsCardinality: () => true,
        cardinalitySelectorFault: () => ({ origin: 'the selector', cause: 'reads nothing', remedy: 'name a folder' }),
      }).violations(),
    ),

  /** A builder whose own selector fault throws. */
  'builder-whose-selector-fault-throws': ({ core }) =>
    keyed(builder(core, [], { assertsCardinality: () => true, cardinalitySelectorFault: boom('cardinalitySelectorFault') }).violations()),

  /** A builder whose own `assertsCardinality()` throws, asked when it examined nothing. */
  'builder-whose-asserts-cardinality-throws': ({ core }) =>
    keyed(builder(core, [], { assertsCardinality: boom('assertsCardinality') }).violations()),

  /** `.expectEmpty()` on a builder that examined two: the declaration has expired. */
  'builder-expected-empty-that-examined-two': ({ core }) => keyed(builder(core, ['a', 'b']).expectEmpty().violations()),

  /** `.expectNonEmpty()` on a builder that examined nothing. */
  'builder-expected-non-empty-that-examined-nothing': ({ core }) => keyed(builder(core, []).expectNonEmpty().violations()),

  /** A builder whose own `sourceEmpty()` throws, asked when nothing was selected. */
  'builder-whose-source-empty-throws': ({ core }) => keyed(builder(core, [], { sourceEmpty: boom('sourceEmpty') }).violations()),

  /** A builder whose `getElements()` throws. */
  'builder-whose-get-elements-throws': ({ core }) => keyed(builder(core, [], { getElements: boom('getElements') }).violations()),

  /** A finding whose `element` is the caller's object, excluded by a pattern that its text matches. */
  'builder-finding-held-element-excluded-by-its-text': ({ core }) =>
    keyed(heldBuilder(core, { element: { toString: () => 'held-a' } }).excluding(/held-a/).violations()),

  /** The same, its `toString` throwing where the exclusion's pattern reads it. */
  'builder-finding-held-element-whose-text-throws-at-an-exclusion': ({ core }) =>
    keyed(heldBuilder(core, { element: { toString: boom('element.toString') } }).excluding(/nothing/).violations()),

  /** A finding whose `message` is the caller's object whose `toString` throws, reported by `check()`. */
  'builder-finding-held-message-whose-text-throws-at-the-report': ({ core }) =>
    heldBuilder(core, { message: { toString: boom('message.toString') } }).check(),

  /** A finding whose `file` is the caller's object whose `toString` throws, read by the waiver scan. */
  'builder-finding-held-file-whose-text-throws-at-the-waiver-scan': ({ core }) =>
    keyed(heldBuilder(core, { file: { toString: boom('file.toString') } }).rule({ id: 'mine/held' }).violations()),

  /** A builder whose condition's `evaluate` throws, checked: the terminal throws it, nothing written. */
  'builder-whose-condition-throws-at-check': ({ core }) => {
    const b = builder(core, ['a']).should().satisfy({ description: 'throws', evaluate: boom('evaluate') })
    return b.check()
  },
}

/** Every scenario's answer, in the order of `scenarios`, with the clone's folder written `<EESS>`. */
export async function answersOf(pkg) {
  const out = {}
  const cwd = process.cwd()
  process.chdir(path.join(pkg.eess, 'packages', 'ts'))
  try {
    for (const [name, scenario] of Object.entries(scenarios)) {
      out[name] = JSON.parse(JSON.stringify(await answered(() => scenario(pkg))).replaceAll(pkg.eess, '<EESS>'))
    }
  } finally {
    process.chdir(cwd)
  }
  return out
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { EESS_ROOT, eessPin } = await import('../eess-root.mjs')
  const pin = eessPin()
  const answers = await answersOf(await packageAt(path.join(EESS_ROOT, 'packages', 'ts'), EESS_ROOT))
  const out = path.resolve(import.meta.dirname, '../cases/host')
  mkdirSync(out, { recursive: true })
  const cases = Object.keys(scenarios).map((name) => ({ key: name, answer: answers[name] }))
  writeFileSync(path.join(out, 'eess-ts-unreached.json'), `${JSON.stringify({ schema: 'eess-host-cases/1', package: 'eess-ts', commit: pin.commit, scenarios: 'record/ts-host-unreached.mjs', cases }, null, 2)}\n`)
  console.log(`recorded ${cases.length} host cases of eess-ts (the kernel's paths eess's tests do not reach) at ${pin.commit}`)
}
