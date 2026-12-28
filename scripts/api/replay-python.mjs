/**
 * Python in the case replay (`replay.mjs`; plan 0686, task 82): how an author writes a plan's calls and values in
 * Python, and how what was written is run on Python's builders (`replay_python.py`). A value is written by the type
 * the layout gives its place (`python-layout.mjs`), for a key of a dict of eess's is spelled and one of the author's
 * own is not.
 *
 * `EESS_PYTHON` names an interpreter that has the builders and mypy's reader of them installed, as an author's has;
 * without it `python3` is asked. One that has none of them is an error, never a language left out.
 */
import { spawnSync } from 'node:child_process'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { descriptionOf, layouts, moduleOf, snake, wordOf } from './emit-python.mjs'
import { isChain } from './recorded-rules.mjs'

const isObject = (v) => typeof v === 'object' && v !== null
const HERE = dirname(fileURLToPath(import.meta.url))

export const python = {
  name: 'python',
  dialects: ['eess-md', 'eess-gherkin', 'eess-mermaid'],
  // No Python author gives an argument as nothing, or writes `d`, `g` or `y`; a function's text stays in Python.
  lacks: { undefined: true, flags: 'dgy', sources: true },
  unwritable: [
    ['a predicate that says more than what it tests, which only TypeScript writes', saysMore],
    [
      // `select()` is offered (plan 1075). Python writes and sends the chain of filters before it, and no `select` step, so the
      // recorded plan is not the one it makes: these are not compared here, and their filters are held by the rules written
      // in both languages alone (`packages/crossvalidate/tests/fixtures/a-correspondence`; plan 1062, group I).
      "a selection, whose `select` is no step of Python's: the filters before it are not replayed",
      selects,
    ],
    ["a call Python's builders leave out, each with why (`python-layout.mjs`)", leftOut],
    ["steps in an order that Python's stages do not have", stray],
  ],
  // What the engine refuses of a call is said of the pattern as it was written.
  refusal: (threw) => threw.replace(/\/[dgy]+(?=[\s,.])/g, '/'),
  write: (chain) => call(chain),
  run,
}

// ─── What Python has of a plan ──────────────────────────────────────────────────────────────────────────────

/** The dialect a chain begins in, laid out for Python, with the function: nothing where it has none. */
function startOf({ name }) {
  for (const [dialect, { api, leftOut: out }] of layouts()) {
    const f = api.functions.find((x) => x.name === name)
    if (f || out.has(name)) return { dialect, api, function: f }
  }
  return undefined
}

/** Each step of a chain with the callable that writes it; one Python's stages do not have there has none. */
function walked([head, ...steps]) {
  const start = startOf(head)
  if (!start?.function) return [{ step: head }]
  const classes = [...layouts().values()].flatMap(({ api }) => api.classes)
  const classOf = (name) => classes.find((c) => c.name === name)
  const methodOf = (c, name) => {
    for (let at = c; at; at = classOf(at.extends?.[0]?.name)) {
      const found = at.methods.find((m) => m.name === name)
      if (found) return found
    }
    return undefined
  }
  const calls = [{ step: head, callable: start.function }]
  let at = classOf(start.function.returns.class?.name)
  for (const step of steps) {
    const callable = methodOf(at, step.name)
    calls.push({ step, callable })
    if (!callable) break
    at = callable.returns.self ? at : classOf(callable.returns.class.name)
  }
  return calls
}

function leftOut(v) {
  if (!isChain(v)) return false
  const start = startOf(v.chain[0])
  return (
    start !== undefined &&
    (!start.function ||
      v.chain.some((s) =>
        [...layouts().values()].some((l) => l.leftOut.has(`RuleBuilder.${s.name}`)),
      ))
  )
}

function selects(v) {
  return isChain(v) && v.chain.some((s) => s.name === 'select')
}

function stray(v) {
  return (
    isChain(v) && !selects(v) && !leftOut(v) && walked(v.chain).some(({ callable }) => !callable)
  )
}

/** `definePredicate(description, test)` makes no more than these; `undecided` and `globs` are TypeScript's. */
function saysMore(v) {
  if (v?.opaque !== 'object with functions') return false
  const members = [...(v.members ?? []), ...Object.keys(v.data ?? {})].filter(
    (m) => m !== 'description',
  )
  return ['test', 'evaluate'].some((m) => members.includes(m)) && members.length > 1
}

// ─── A plan as its rule ─────────────────────────────────────────────────────────────────────────────────────

function call(chain) {
  const { dialect, function: f } = startOf(chain[0])
  return walked(chain)
    .map(({ step, callable }, i) => {
      const name = i ? snake(step.name) : `${moduleOf(dialect, f.entryPoint)}.${snake(step.name)}`
      return `${name}(${given(callable, step.args).join(', ')})`
    })
    .join('.')
}

/** The arguments of a call: those by their place, and its options by their names. */
function given({ name, params, options }, args) {
  const last = params.at(-1)
  const placed = last?.rest ? args.length : params.length
  const written = args.slice(0, placed).map((v, i) => value(v, (params[i] ?? last).type))
  const [more, ...none] = args.slice(placed)
  if (none.length || (more !== undefined && !options))
    throw new Error(`${name}() takes no more than ${placed}`)
  return more === undefined
    ? written
    : [...written, ...fields(more, options.fields, (key, text) => `${key}=${text}`)]
}

/** The fields of an object of eess's, each written by `one` with its name as Python has it. */
const fields = (object, all, one) =>
  Object.entries(object).map(([key, v]) => {
    // One eess does not have, which the recorded case was refused for, is written all the same.
    return one(snake(key), value(v, all.find((f) => f.name === key)?.type))
  })

function value(v, type = {}) {
  const forms = type.either ?? [type]
  const form = (word) => forms.find((t) => t[word])?.[word]
  if (v === null) return 'None'
  if (typeof v === 'boolean') return v ? 'True' : 'False'
  if (typeof v === 'string' && form('oneOf')?.includes(v)) return JSON.stringify(wordOf(v))
  if (!isObject(v)) return JSON.stringify(v)
  if (Array.isArray(v)) return `[${v.map((x) => value(x, form('list'))).join(', ')}]`
  if (isChain(v)) return call(v.chain)
  if (typeof v.regex === 'string')
    return `eess.pattern(${[v.regex, ...(v.flags ? [v.flags] : [])].map((t) => JSON.stringify(t)).join(', ')})`
  if (typeof v.corpus === 'string') return `held(${JSON.stringify(v.corpus)})`
  if (v.as === 'function') return `hand(${v.host})`
  if (v.host !== undefined)
    return `eess.define_${v.as}(${JSON.stringify(v.description)}, hand(${v.host}))`
  const dict = form('dict')
  const entries = dict
    ? fields(v, descriptionOf(dict.name).fields, (key, text) => `${JSON.stringify(key)}: ${text}`)
    : Object.entries(v).map(
        ([key, x]) => `${JSON.stringify(key)}: ${value(x, form('map')?.values)}`,
      )
  return `{${entries.join(', ')}}`
}

// ─── The rules, run ─────────────────────────────────────────────────────────────────────────────────────────

async function run(rules) {
  const interpreter = process.env.EESS_PYTHON ?? 'python3'
  const asked = rules.map(({ id, corpus, text }) => ({ id, corpus, text }))
  const ran = spawnSync(interpreter, ['-I', join(HERE, 'replay_python.py')], {
    input: JSON.stringify(asked),
    encoding: 'utf8',
    maxBuffer: 1 << 30,
  })
  if (ran.status !== 0)
    throw new Error(
      `${interpreter} did not run the rules: ${ran.error?.message ?? ran.stderr}\nIt is an interpreter with eess's packages for Python installed: name it in EESS_PYTHON.`,
    )
  return new Map(Object.entries(JSON.parse(ran.stdout)))
}
