/**
 * The recorded plans as rules an author can write again (plan 0686, task 79), for `replay.mjs`: read from the
 * cases once, each value in the form a request has it in (the plan's schema,
 * `native/conformance/eess-plan-1.schema.json`), without what the language that writes it lacks, and with the
 * reason where no author writes it at all.
 *
 * A caller's function is `{ host, as, … }`, as a request writes it, and `host` is its number in the plan: the
 * emitter gives it to the function it writes and the language's `run` gives it back, so that a function put in
 * another's place is seen where no text of it is sent. What was recorded of its text stands beside it: `source`,
 * or `members`, of a predicate or a condition, the text of each of its functions.
 */
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, isAbsolute, join } from 'node:path'
import { isOutside } from './plan-values.mjs'
import { ROOT } from './recorders.mjs'

const json = (file) => JSON.parse(readFileSync(join(ROOT, file), 'utf8'))
const isObject = (v) => typeof v === 'object' && v !== null
export const isChain = (v) => Array.isArray(v?.chain)

/** Each value of a plan, the plan itself among them. */
export function* valuesOf(value) {
  yield value
  if (isObject(value)) for (const inner of Object.values(value)) yield* valuesOf(inner)
}

/**
 * Functions of eess's that a case names by the module they are in: the names an entry point exports them by.
 */
const EXPORTED_AS = new Map([
  ['internal:conditions/dependency.ts notImportFrom', 'conditionNotImportFrom'],
  ['internal:predicates/module.ts notImportFrom', 'predicateNotImportFrom'],
  ['internal:conditions/call.ts notHaveCallbackContaining', 'callNotHaveCallbackContaining'],
])
const exported = (head) => {
  const name = EXPORTED_AS.get(`${head.from} ${head.name}`)
  return name ? { name, args: head.args } : head
}

/**
 * What the native release took out (finding 6072), by the name a recorded plan has it under: methods, some of
 * whose names a function that stays has too (`shouldExtend`), and functions.
 */
const removed = json('native/conformance/cases/removed-api.json')
const GONE_METHODS = new Set(Object.keys(removed.aliases))
const GONE_FUNCTIONS = new Set(Object.keys(removed.functions))

/** The recorded cases whose plan does not say all that the test gave, each with why. */
const NOT_WHAT_WAS_GIVEN = new Map([
  [
    'code-block-parse#bbb81b3c18ec',
    "a list of the test's own class, which a plan writes as an empty one",
  ],
  [
    'queries/in-documents#99e0cdd2ef60',
    'a function that reads what only its test holds, asked as it was written',
  ],
  [
    'queries/in-documents#cf8676d29c3a',
    'a predicate asked of an element, which its plan does not hold',
  ],
  [
    'queries/builders__unjudged-box-mark#dd982b3975f3',
    'a value that is `undefined`, which its refusal names',
  ],
])

/** Roots of recorded corpora that hold no document, which a corpus declares (`expectEmptyRoots`) since bug 0478. */
const EMPTY_ROOTS = ['src/**/*.ts', 'pkg-*/**']
/**
 * The call that loaded a corpus, as it is written today. The function cannot tell an argument given as `undefined`
 * from one left out (the seam's `passed`), so neither does what it records.
 */
function loading({ made }) {
  const [given, ...rest] = made.args.filter((a) => a !== null)
  const empty = EMPTY_ROOTS.filter((root) => given.roots?.includes(root))
  return { ...made, args: [empty.length ? { ...given, expectEmptyRoots: empty } : given, ...rest] }
}

/**
 * Why no author writes a plan, in any language: `[why, whether a value of the plan is such]`. The plan is left
 * out, and counted by the reason. One no recorded plan has is stale (`replay.test.mjs`).
 */
export const UNWRITABLE = [
  ['a builder class the test wrote itself', (v) => v?.handWritten !== undefined],
  ['a corpus the test built by hand', (v, by, corpora) => corpora.get(v?.corpus) === null],
  [
    'a function of eess that no entry point exports',
    (v) => isChain(v) && isOutside(exported(v.chain[0])) && v.chain[0].handWritten === undefined,
  ],
  [
    'a step the native release took out',
    (v) => isChain(v) && v.chain.some((s, i) => (i ? GONE_METHODS : GONE_FUNCTIONS).has(s.name)),
  ],
  ['an object that is no data', (v) => /^(?:an )?instance of |^unreadable$/.test(v?.opaque ?? '')],
]

/** Where a dialect's plans are recorded: the rules its tests judged, by either recorder, and those they asked something of. */
const FOLDERS = ['', 'queries/', 'rules/']

/** A dialect's case files, each with its folder and name. */
function* caseFiles(dialect) {
  for (const folder of FOLDERS) {
    const at = join(ROOT, 'native/conformance/cases', folder, dialect)
    for (const file of existsSync(at) ? readdirSync(at).sort() : []) {
      if (!file.endsWith('.json')) continue
      const read = json(`native/conformance/cases/${folder}${dialect}/${file}`)
      // `decided.json` and its like are no case files.
      if (Array.isArray(read.cases))
        yield { name: `${folder}${file.slice(0, -'.json'.length)}`, ...read }
    }
  }
}

/** A case's plan as its author wrote it: `rules/` holds the terminal too, which the kernel answers and no plan has. */
const ruleOf = ({ plan, terminal }) =>
  isChain(plan) && terminal !== undefined && plan.chain.at(-1).name === terminal
    ? { ...plan, chain: plan.chain.slice(0, -1) }
    : plan

/**
 * The files a corpus was loaded from: its documents, and a file for each root that names others, whose own names the
 * case of a corpus of the repository's does not hold. An unrecorded text is empty.
 */
function filesOf({ made, documents, fileIndex = [], files = {} }) {
  const roots = made.args[0].roots ?? []
  const others = fileIndex.length ? fileIndex : roots.map((root) => root.replaceAll(/\*+/g, 'x'))
  const paths = [
    ...documents.map((d) => d.relPath),
    ...others.filter((path) => !path.endsWith('.md')),
  ]
  return Object.fromEntries(paths.map((path) => [path, files[path] ?? '']))
}

/**
 * A dialect's recorded plans, each once: `{ id, dialect, chain, corpora, threw, unwritable }`. `id` is the case
 * file and the case's key, `threw` what the case was refused with, `corpora` the ids it names, and `unwritable`
 * why no author writes it, in any language or in `language`. A corpus is one too, by the call that loaded it,
 * with its `corpus` id and the `files` it was loaded from.
 */
export function recordedRules(dialect, by, language) {
  const files = [...caseFiles(dialect)]
  const loaded = new Map(
    files.flatMap((f) => Object.entries(f.corpora ?? {})).map(([id, c]) => [id, c.made ?? null]),
  )
  const unwritable = [...UNWRITABLE, ...(language.unwritable ?? [])]
  const rules = new Map()
  const corpora = new Map()
  const add = (to, key, id, plan, more) => {
    const values = [...valuesOf(plan)]
    const is = ([, such]) => values.some((v) => such(v, by, loaded))
    const reason = NOT_WHAT_WAS_GIVEN.get(id) ?? unwritable.find(is)?.[0]
    const chain = reason
      ? plan.chain
      : named(id, () => new Request(by, language.lacks).plan(plan).chain)
    const ids = values.flatMap((v) => (typeof v?.corpus === 'string' ? [v.corpus] : []))
    to.set(key, { id, dialect, chain, corpora: ids, unwritable: reason, ...more })
  }
  for (const { name, cases, corpora: held } of files) {
    for (const [id, corpus] of Object.entries(held ?? {}))
      if (corpus.made && !corpora.has(id))
        add(
          corpora,
          id,
          `${name}#${id}`,
          { chain: [loading(corpus)] },
          { corpus: id, files: filesOf(corpus) },
        )
    for (const recorded of cases) {
      const { key, threw, terminal, module } = recorded
      const plan = ruleOf(recorded)
      const id = `${name}#${key}`
      // What a test called by itself, with no plan recorded: a function, which answers.
      if (!plan && module !== undefined) continue
      if (!isChain(plan)) throw new Error(`${id}: the case has no plan`)
      const text = JSON.stringify(plan)
      // What a terminal threw is the rule's verdict, and refuses no plan.
      const refused = terminal === undefined ? refusal(threw) : undefined
      if (!rules.has(text)) add(rules, text, id, plan, { threw: refused })
    }
  }
  return [...corpora.values(), ...rules.values()]
}

/** The words a case was refused with: it keeps the error's name before them, and of a long one the first 300 characters. */
const refusal = (threw) => threw?.message ?? threw?.slice(threw.indexOf(': ') + 2)

/** What `make` makes of a case, and what stops it with the case's name. */
export function named(id, make) {
  try {
    return make()
  } catch (error) {
    throw new Error(`${id}: ${error.message}`, { cause: error })
  }
}

/** What of an object holding a caller's functions says that a request calls it as one, and what it is. */
const CALLED = [
  ['test', 'predicate'],
  ['evaluate', 'condition'],
]

/**
 * One recorded plan as a request has it, its functions numbered, from a language that `lacks`:
 *
 * - `undefined`: an argument or an option a test gave as `undefined`, or options with none given, which a plan of
 *   TypeScript's has as `null` and as `{}`, are arguments left out (the schema's `plan-with-no-null`);
 * - `flags`: a pattern's flags its author does not write. A search for every match is the step's own to ask for.
 *
 * That the engine answers a plan alike with and without them is a test of its own (`replay.test.mjs`).
 */
class Request {
  #by
  #lacks
  #functions = 0

  constructor(by, lacks) {
    this.#by = by
    this.#lacks = lacks
  }

  plan({ chain: [head, ...steps] }) {
    const chain = [exported(head), ...steps]
    const calls = [...this.#by.calls(chain)]
    const from = this.#by.functionOf(chain[0])?.function.plan.from
    return {
      chain: chain.map(({ name, args }, i) => ({
        name,
        ...(i ? {} : { from }),
        // `smells` is a namespace, which is not called.
        ...(args === undefined
          ? {}
          : {
              args: this.#given(
                name,
                args.map((a) => this.#value(a)),
                calls[i],
              ),
            }),
      })),
    }
  }

  /** The arguments as an author gives them: without those that are none, where the language has no `undefined`. */
  #given(name, args, call) {
    if (!this.#lacks.undefined || !call) return args
    const {
      dialect,
      callable: { overloads, params },
    } = call
    const types = (overloads ?? [{ params }]).map((s) => s.params)
    const given = args.map((a, i) => {
      const options = types.map((p) => p[i]?.type).find((t) => t && this.#by.optionsIn(dialect, t))
      return this.#by.given(dialect, options ?? {}, a)
    })
    while (given.length && given.at(-1) === undefined) given.pop()
    if (given.includes(undefined))
      throw new Error(`${name}(): an argument that is none, before one that is given`)
    return given
  }

  #function = (source) => ({ host: this.#functions++, as: 'function', source })

  #value(v) {
    if (Array.isArray(v)) return v.map((x) => this.#value(x))
    if (!isObject(v)) return v
    if (isChain(v)) return { ...this.plan(v), ...this.#by.answeredBy(v.chain) }
    if (v.opaque === 'function') return this.#function(v.source)
    if (v.opaque === 'object with functions') return this.#withFunctions(v)
    if (typeof v.regex === 'string') {
      const flags = [...v.flags].filter((f) => !this.#lacks.flags?.includes(f)).join('')
      return { regex: v.regex, flags }
    }
    return this.#fields(v)
  }

  #fields = (v) => Object.fromEntries(Object.entries(v).map(([k, x]) => [k, this.#value(x)]))

  #withFunctions({ members, sources, description, data }) {
    // The cases' first recorder wrote the description beside the data, where a builder's plan has it within.
    const own = this.#fields({ ...(description === undefined ? {} : { description }), ...data })
    const [, as] = CALLED.find(([m]) => members.includes(m)) ?? []
    if (!as)
      return { ...own, ...Object.fromEntries(members.map((m) => [m, this.#function(sources[m])])) }
    const undecided = members.includes('undecided') ? { undecided: true } : {}
    return { host: this.#functions++, as, ...own, ...undecided, members: sources }
  }
}

/** The calls whose arguments are paths eess reads as it is called. */
const OPENED = new Set(['project', 'workspace'])

/** The repository a case was recorded in, whose own files some name. */
const RECORDED_IN = '<EESS>'

/**
 * A rule whose calls name what is on the disk as it is made, there: a file of the repository's, or, under `folder`, a
 * tsconfig and a corpus's documents.
 */
export function staged(rule, folder) {
  const write = (at, text) => {
    mkdirSync(dirname(at), { recursive: true })
    writeFileSync(at, text)
    return at
  }
  const opened = (path) =>
    Array.isArray(path)
      ? path.map(opened)
      : write(join(folder, isAbsolute(path) ? 'absolute' : 'relative', path), '{ "files": [] }\n')
  const on = (v) => {
    if (Array.isArray(v)) return v.map(on)
    if (typeof v === 'string' && v.startsWith(`${RECORDED_IN}/`))
      return `${ROOT.replace(/\/$/, '')}${v.slice(RECORDED_IN.length)}`
    if (!isObject(v)) return v
    if (OPENED.has(v.name)) return { ...v, args: v.args.map(opened) }
    return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, on(x)]))
  }
  const chain = on(rule.chain)
  const [{ args: [options] = [] }] = chain
  if (rule.corpus !== undefined && options.cwd !== undefined) {
    options.cwd = join(folder, 'corpora', rule.corpus)
    for (const [path, text] of Object.entries(rule.files)) write(join(options.cwd, path), text)
  }
  return { ...rule, chain }
}
