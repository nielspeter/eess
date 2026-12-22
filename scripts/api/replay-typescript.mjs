/**
 * TypeScript in the case replay (`replay.mjs`): how an author writes a plan's calls and values, and how what
 * was written is run on the built packages. The plans were recorded from TypeScript's builders, so this one
 * proves the replay: that a plan can be written back as its rule, and that one that was not is seen.
 */
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, isAbsolute, join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { Script } from 'node:vm'
import { ROOT } from './recorders.mjs'

export const typescript = {
  name: 'typescript',
  dialects: ['eess-md', 'eess-ts'],
  sources: true,
  write: chain,
  run,
}

// ─── A plan as its rule ─────────────────────────────────────────────────────────────────────────────────────

/** What a rule's text calls beside eess: the stage's (`Stage`), and no name an import takes. */
const STAGED = ['at', 'corpusHeld', 'answered']
/** The calls whose texts are paths eess reads as it is called: written through `at()`, which puts a file there. */
const OPENED = new Set(['project', 'workspace'])

function chain([head, ...steps], by) {
  const given = (args) => args.map((a) => value(a, by)).join(', ')
  const opened = (args) =>
    args.map(function path(a) {
      return Array.isArray(a) ? `[${a.map(path).join(', ')}]` : `at(${value(a, by)})`
    })
  const args = OPENED.has(head.name) ? opened(head.args).join(', ') : given(head.args ?? [])
  // `smells` is a namespace, which is not called.
  const first = `${imported(head, by)}${head.args === undefined ? '' : `(${args})`}`
  return [first, ...steps.map((s) => `${s.name}(${given(s.args)})`)].join('.')
}

/** The function a chain begins with, by the entry point that exports it: `moduleOf` puts its import's name there. */
function imported(head, by) {
  const { dialect, function: f } = by.functionOf(head) ?? {}
  if (!f) throw new Error(`no entry point exports ${head.name} (${head.from})`)
  const entry = `${by.apis.get(dialect).package}${f.entryPoints[0].slice(1)}`
  const waited = (f.overloads ?? [f]).some(({ returns }) => returns?.promise)
  return `${waited ? 'await ' : ''}${importOf(entry, f.name)}`
}
const importOf = (entry, name) => `\u{1}${entry}\u{2}${name}\u{3}`
const IMPORT = /\u{1}([^\u{2}]*)\u{2}([^\u{3}]*)\u{3}/gu

function value(v, by) {
  const list = (items) => `[${items.map((x) => value(x, by)).join(', ')}]`
  const object = (fields, members = []) =>
    `{ ${[...fields.map(([k, x]) => `${key(k)}: ${value(x, by)}`), ...members].join(', ')} }`
  // An argument given as `undefined`, which a plan writes so.
  if (v === null) return 'undefined'
  if (typeof v !== 'object') return JSON.stringify(v)
  if (Array.isArray(v)) return list(v)
  if (v.chain) {
    const answered = by.answeredBy(v.chain)
    return answered
      ? `answered(${JSON.stringify(answered)}, ${chain(v.chain, by)})`
      : chain(v.chain, by)
  }
  // `RegExp.source`, which has escaped what a literal must.
  if (typeof v.regex === 'string') return `/${v.regex}/${v.flags}`
  if (v.set) return `new Set(${list(v.set)})`
  if (typeof v.corpus === 'string') return `corpusHeld(${JSON.stringify(v.corpus)})`
  if (v.opaque === 'function') return `(${v.source})`
  if (v.opaque === 'object with functions') {
    const data = {
      ...(v.description === undefined ? {} : { description: v.description }),
      ...v.data,
    }
    return object(
      Object.entries(data),
      v.members.map((m) => member(m, v.sources[m])),
    )
  }
  if (v.opaque !== undefined || v.map) throw new Error(`no TypeScript for ${JSON.stringify(v)}`)
  return object(Object.entries(v))
}

const key = (name) => (/^[A-Za-z_$][\w$]*$/.test(name) ? name : JSON.stringify(name))

/** A member that is a function: its text, where that is a method's (`test(x) { … }`), which names it itself. */
function member(name, source) {
  try {
    new Script(`(${source}\n)`)
    return `${key(name)}: ${source}`
  } catch (error) {
    if (error instanceof SyntaxError) return source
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
    return `  [${JSON.stringify(id)}, async () => ${rule}],`
  })
  const lines = [...imports.values()].map(({ line }) => line)
  return `${lines.join('\n')}\n\nexport const rulesOf = ({ ${STAGED.join(', ')} }) => [\n${made.join('\n')}\n]\n`
}

async function run(rules, by) {
  // Under the repository, so that the packages are the workspace's own; the projects, outside it.
  const cache = join(ROOT, 'node_modules/.cache')
  mkdirSync(cache, { recursive: true })
  const here = mkdtempSync(join(cache, 'api-replay-'))
  const outside = mkdtempSync(join(tmpdir(), 'api-replay-'))
  try {
    const file = join(here, 'rules.mjs')
    writeFileSync(file, moduleOf(rules))
    const { rulesOf } = await import(pathToFileURL(file))
    const { corpus } = await import('@nielspeter/eess-md')
    const stage = new Stage(outside, corpus)
    const planOf = await planReader(stage, by)
    const made = new Map()
    for (const [id, make] of rulesOf(stage)) made.set(id, await planOf(make))
    return made
  } finally {
    for (const folder of [here, outside]) rmSync(folder, { recursive: true, force: true })
  }
}

/** What a rule stands on while it is made, and how its plan names it: this run's, and no part of the rule. */
class Stage {
  #folder
  #corpusOf
  #corpora = new Map()
  /** What a plan names a value by, where the value itself is none of the plan's: a corpus, an answer. */
  #named = new Map()

  constructor(folder, corpusOf) {
    this.#folder = folder
    this.#corpusOf = corpusOf
  }

  #written(path, text) {
    const file = join(this.#folder, isAbsolute(path) ? 'absolute' : 'relative', path)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, text)
    return file
  }

  /** A path `project()` reads as it is called: a tsconfig is there. */
  at = (path) => this.#written(path, '{ "files": [] }\n')

  /** The corpus a plan names by its id, on disk, as `resolve({ externalRoots })` asks for. */
  corpusHeld = (id) => {
    if (!this.#corpora.has(id)) {
      const cwd = dirname(this.#written(`corpora/${id}/a.md`, `# ${id}\n`))
      const held = this.#corpusOf({ cwd, roots: ['**/*.md'] })
      this.#corpora.set(id, held)
      this.#named.set(held, { corpus: id })
    }
    return this.#corpora.get(id)
  }

  /** What a call answered as the rule was written: named by the call, wherever a plan holds it. */
  answered = (call, answer) => {
    this.#named.set(answer, { answered: call })
    return answer
  }

  refer = (v) => this.#named.get(v)

  /** A plan with the paths its rule was written with. */
  without(plan) {
    const text = JSON.stringify(plan)
      .replaceAll(`${this.#folder}/absolute/`, '/')
      .replaceAll(`${this.#folder}/relative/`, '')
    return JSON.parse(text)
  }
}

/** Thrown out of a preset the first time it asks the engine for a receipt: what it was called with. */
class PresetCalled extends Error {
  constructor(step) {
    super(`${step.name}() was called`)
    this.step = step
  }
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
  const planned = (steps) =>
    stage.without(
      internal.nativeChainToPlan(steps, { opaque: [], unrecorded: [], refer: stage.refer }),
    )
  return async (make) => {
    try {
      const made = await make()
      if (Object(made) !== made) return { threw: `what it made has no plan: ${String(made)}` }
      // A builder that took no step yet has only the fields its first call set.
      internal.nativeHeadRecorded(made)
      const steps = internal.nativeRecipes.get(made)
      return steps ? planned(steps) : { threw: 'what it made has no plan' }
    } catch (error) {
      if (error instanceof PresetCalled) return planned([error.step])
      return { threw: error.message }
    }
  }
}
