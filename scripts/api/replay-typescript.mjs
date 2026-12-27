/**
 * TypeScript in the case replay (`replay.mjs`): how an author writes a plan's calls and values, and how what
 * was written is run on the built packages. The plans were recorded from TypeScript's builders, so this one
 * proves the replay: that a plan can be written back as its rule, and that one that was not is seen.
 */
import { createRequire } from 'node:module'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { Script } from 'node:vm'
import { ROOT } from './recorders.mjs'

export const typescript = {
  name: 'typescript',
  dialects: ['eess-md', 'eess-gherkin', 'eess-mermaid', 'eess-ts'],
  lacks: {},
  write: chain,
  run: (rules, by) => onStage(rules, (stage) => planReader(stage, by)),
}

// ─── A plan as its rule ─────────────────────────────────────────────────────────────────────────────────────

/** What a rule's text calls beside eess: the stage's (`Stage`), and no name an import takes. */
const STAGED = ['hand', 'corpusHeld', 'waited', 'answered']

function chain([head, ...steps], by) {
  const given = (args) => args.map((a) => value(a, by)).join(', ')
  // `smells` is a namespace, which is not called.
  const first = `${imported(head, by)}${head.args === undefined ? '' : `(${given(head.args)})`}`
  return [first, ...steps.map((s) => `${s.name}(${given(s.args)})`)].join('.')
}

/** The function a chain begins with, after the entry point that exports it, which `moduleOf` makes an import of. */
function imported(head, by) {
  const { dialect, function: f } = by.functionOf(head) ?? {}
  if (!f) throw new Error(`no entry point exports ${head.name} (${head.from})`)
  return importOf(`${by.apis.get(dialect).package}${f.entryPoints[0].slice(1)}`, f.name)
}
const importOf = (entry, name) => `/*${entry}*/ ${name}`
const IMPORT = /\/\*(@nielspeter\/[^*]*)\*\/ ([\w$]+)/g

function value(v, by) {
  const list = (items) => `[${items.map((x) => value(x, by)).join(', ')}]`
  const fields = (o) => Object.entries(o).map(([k, x]) => `${key(k)}: ${value(x, by)}`)
  // An argument given as `undefined`, which a plan writes so.
  if (v === null) return 'undefined'
  if (typeof v !== 'object') return JSON.stringify(v)
  if (Array.isArray(v)) return list(v)
  if (v.chain) {
    const made = chain(v.chain, by)
    if (v.waited) return `await waited(${made})`
    return v.answered ? `answered(${JSON.stringify(v.answered)}, ${made})` : made
  }
  // `RegExp.source`, which has escaped what a literal must.
  if (typeof v.regex === 'string') return `/${v.regex}/${v.flags}`
  if (v.set) return `new Set(${list(v.set)})`
  if (typeof v.corpus === 'string') return `corpusHeld(${JSON.stringify(v.corpus)})`
  if (v.as === 'function') return `hand(${v.host}, ${functionOf(v.source)})`
  if (v.host !== undefined) {
    const { host, as: _, undecided: __, members, ...own } = v
    const functions = Object.entries(members).map(([m, source]) => member(m, source))
    return `hand(${host}, { ${[...fields(own), ...functions].join(', ')} })`
  }
  if (v.opaque !== undefined || v.map) throw new Error(`no TypeScript for ${JSON.stringify(v)}`)
  return `{ ${fields(v).join(', ')} }`
}

const key = (name) => (/^[A-Za-z_$][\w$]*$/.test(name) ? name : JSON.stringify(name))

/** A member that is a function: its text, where that is a method's (`test(x) { … }`), which names it itself. */
const member = (name, source) => (isExpression(source) ? `${key(name)}: ${source}` : source)

/** A function's text as an expression: a method's stands in an object, of which it is the only member. */
const functionOf = (source) =>
  isExpression(source) ? `(${source})` : `Object.values({ ${source} })[0]`

function isExpression(source) {
  try {
    new Script(`(${source}\n)`)
    return true
  } catch (error) {
    if (error instanceof SyntaxError) return false
    throw error
  }
}

// ─── The rules, run ─────────────────────────────────────────────────────────────────────────────────────────

/** Every rule in one module, each function it calls imported once. */
function moduleOf(rules) {
  const imports = new Map()
  const taken = new Set(STAGED)
  const local = (entry, name) => {
    const at = `${entry} ${name}`
    if (!imports.has(at)) {
      let free = name
      for (let n = 2; taken.has(free); n++) free = `${name}${n}`
      taken.add(free)
      imports.set(at, { free, line: `import { ${name} as ${free} } from ${JSON.stringify(entry)}` })
    }
    return imports.get(at).free
  }
  const made = rules.map(({ id, text }) => {
    const rule = text.replace(IMPORT, (_, entry, name) => local(entry, name))
    // What waits for nothing answers at once: a corpus, which a rule is given as it is written.
    return `  [${JSON.stringify(id)}, ${rule.includes('await waited(') ? 'async ' : ''}() => ${rule}],`
  })
  const lines = [...imports.values()].map(({ line }) => line)
  return `${lines.join('\n')}\n\nexport const rulesOf = ({ ${STAGED.join(', ')} }) => [\n${made.join('\n')}\n]\n`
}

/** Each rule's `make` read with what `reader` makes of the stage it stands on, by the rule's id. */
async function onStage(rules, reader) {
  // Under the repository, so that the packages are the workspace's own.
  const cache = join(ROOT, 'node_modules/.cache')
  mkdirSync(cache, { recursive: true })
  const here = mkdtempSync(join(cache, 'api-replay-'))
  try {
    const file = join(here, 'rules.mjs')
    writeFileSync(file, moduleOf(rules))
    const { rulesOf } = await import(pathToFileURL(file))
    const stage = new Stage(await import('@nielspeter/eess/internal'))
    const makers = new Map(rulesOf(stage))
    for (const { id, corpus } of rules) if (corpus) stage.corpora.set(corpus, makers.get(id))
    const read = await reader(stage)
    const answers = new Map()
    for (const [id, make] of makers) answers.set(id, await read(make, id))
    return answers
  } finally {
    rmSync(here, { recursive: true, force: true })
  }
}

/** What a rule stands on while it is made, and how its plan names it: by its call, its id or its number. */
class Stage {
  /** What loads each corpus, by its id: itself a rule, whose call is recorded. */
  corpora = new Map()
  #internal
  #held = new Map()
  #named = new Map()
  /** The number of each function a rule holds, and of a predicate or a condition, whole. */
  #numbers = new Map()

  constructor(internal) {
    this.#internal = internal
  }

  /** The corpus a plan names by its id. */
  corpusHeld = (id) => {
    if (!this.#held.has(id)) {
      const held = this.corpora.get(id)()
      this.#held.set(id, held)
      this.#named.set(held, () => ({ corpus: id }))
    }
    return this.#held.get(id)
  }

  /** A caller's function, by the number its plan has it under. */
  hand = (host, given) => {
    this.#numbers.set(given, host)
    return given
  }

  /** What a promise a call made is answered with, which a plan has as that call. */
  waited = async (promise) => {
    const steps = this.#internal.nativeRecipes.get(promise)
    const answer = await promise
    if (steps) this.#named.set(answer, () => ({ chain: this.planned(steps) }))
    return answer
  }

  /** What a question was answered with as the rule was written: nothing its plan holds says what was asked. */
  answered = (call, answer) => {
    this.#named.set(answer, () => ({ answered: call }))
    return answer
  }

  planned = (steps) => this.#internal.nativeChainToPlan(steps, this.#context)
  #plan = (v) => this.#internal.nativeToPlan(v, this.#context)
  #fields = (entries) => Object.fromEntries(entries.map(([k, v]) => [k, this.#plan(v)]))

  #refer = (v) => {
    if (this.#named.has(v)) return this.#named.get(v)()
    const host = this.#numbers.get(v)
    if (typeof v === 'function')
      return host === undefined ? undefined : { host, as: 'function', source: `${v}` }
    // What a call of eess's made is that call, whatever it holds of the caller's.
    if (this.#internal.nativeRecipes.has(v)) return undefined
    const entries = Object.entries(v)
    const isFunction = ([, x]) => typeof x === 'function'
    if (host === undefined)
      return !Array.isArray(v) && entries.some(([, x]) => this.#numbers.has(x))
        ? this.#fields(entries)
        : undefined
    return {
      host,
      as: 'test' in v ? 'predicate' : 'condition',
      ...this.#fields(entries.filter((e) => !isFunction(e))),
      ...(typeof v.undecided === 'function' ? { undecided: true } : {}),
      members: Object.fromEntries(entries.filter(isFunction).map(([k, x]) => [k, `${x}`])),
    }
  }

  #context = { opaque: [], unrecorded: [], refer: this.#refer }
}

/** Thrown out of a preset the first time it asks the engine for a receipt: what it was called with. */
class PresetCalled extends Error {
  constructor(step) {
    super(`${step.name}() was called`)
    this.step = step
  }
}

/** The checks of a step the engine was asked for, counted where a request leaves the packages for the binding they load. */
const asked = []
const { Engine } = createRequire(import.meta.url)('@nielspeter/eess-binding')
const { judge } = Engine.prototype
Engine.prototype.judge = function (request) {
  if (JSON.parse(request).kind === 'validate') asked.push(request)
  return judge.call(this, request)
}

/**
 * How a rule's plan is read, by the family's own recorder: a builder's is what it recorded, and a preset's is
 * the call its receipts are asked with.
 */
async function planReader(stage, by) {
  const internal = await import('@nielspeter/eess/internal')
  for (const { role, plan } of [...by.apis.values()].flatMap((api) => api.functions))
    if (role === 'preset')
      internal.registerNativePreset(plan.from, plan.name, (args) => {
        throw new PresetCalled({ ...plan, args })
      })
  const planOf = async (make) => {
    try {
      const made = await make()
      if (Object(made) !== made) return { threw: `what it made has no plan: ${String(made)}` }
      // A builder that took no step yet has only the fields its first call set.
      internal.nativeHeadRecorded(made)
      const steps = internal.nativeRecipes.get(made)
      return steps ? { chain: stage.planned(steps) } : { threw: 'what it made has no plan' }
    } catch (error) {
      if (error instanceof PresetCalled) return { chain: stage.planned([error.step]) }
      return { threw: error.message }
    }
  }
  return async (make) => {
    const before = asked.length
    return { ...(await planOf(make)), asked: asked.length - before }
  }
}

/**
 * What the engine answers each rule with, by the rule's id: its findings and how many elements it examined, the
 * answer of what is no rule, or what it was refused with. A rule that states nothing, for a test asked something of it, is asked for all it selects.
 */
export const judged = (rules) => {
  const states = new Map(rules.map(({ id, chain }) => [id, chain.some((s) => s.name === 'should')]))
  return onStage(rules, () => async (make, id) => {
    try {
      const made = await make()
      if (made?.violations === undefined) return { answered: made }
      const found = (states.get(id) ? made : made.should().notExist()).violations()
      return { findings: [...found], examined: found.examined }
    } catch (error) {
      return { refused: error.message }
    }
  })
}
