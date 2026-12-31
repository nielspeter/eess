#!/usr/bin/env node
/**
 * The Python emitter of ADR-027 clause 2 (plan 0686, task 81): a dialect's Python builder, written
 * from its description, `native/api/<dialect>.json` (`eess-api/1`, `native/api/eess-api-1.schema.json`).
 * Its first output is eess-py's (`packages/py/src/eess_py/_builder.py`), whose description is its
 * source; no builder method is written by hand. The emitter owns Python's spelling (`snake`):
 * `snake_case`, a trailing `_` on a keyword (`and_`), keyword-only options, typed for mypy `--strict`;
 * the plan keeps the description's names. What it stands on is written by hand once: eess's runtime for
 * Python, which knows no dialect (`eess.internal`, `packages/core/python`), and the dialect's hook into it
 * (`eess_py._runtime`), which hands both on. A method the description marks `runtime` is there, listed and
 * not written.
 *
 * The kernel's and the TypeScript dialects' descriptions say what TypeScript's builders are; how each reads in
 * Python is `python-layout.mjs`'s and `python-words.mjs`'s, and `emit-python-laid.mjs` writes it.
 *
 *   npm run generate:api        write each description, then each builder from it
 *   npm run check:api           the gate (`scripts/check-api.mjs`): write each again, fail on a difference
 *
 * **What Python calls each step** is `spellings(api)`: the name in the plan → the name in Python, for
 * every step, function and subject of a description.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { Laid, wordOf } from './emit-python-laid.mjs'
import { layOut, staleIn } from './python-layout.mjs'
import { NAMED as NAMES_OF_OTHERS, WORDS as OWN_WORDS } from './python-words.mjs'
import { elementClasses } from './python-elements.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
export { wordOf }
/** The dialects whose descriptions are TypeScript's, with a builder in Python. */
const LAID = ['eess-md', 'eess-gherkin', 'eess-mermaid', 'eess-crossvalidate']
const BUILDER = '_builder.py'
/** The files of a dialect laid out for Python: its builder's, one for each entry point, and its spelling's. */
const laid = (dialect, folder, entryPoints) => [
  ...Object.entries(entryPoints).map(([file, entryPoint]) => [
    dialect,
    `${folder}/${file}`,
    (api, from, { of }) => of(api).file(from, entryPoint),
  ]),
  ...(dialect === 'kernel'
    ? []
    : [[dialect, `${folder}/_steps.py`, (api, from, { of }) => of(api).spellingFile(from)]]),
]
/** What is generated: `[dialect, the file, its writer]`. */
export const TARGETS = [
  ...laid('kernel', 'packages/core/python/src/eess', { [BUILDER]: '.' }),
  ['kernel', 'packages/core/python/src/eess/_steps.py', (api, from) => emitRuleSteps(api, from)],
  ...laid('eess-md', 'packages/md/python/src/eess_md', {
    [BUILDER]: '.',
    'rules/adr.py': './rules/adr',
    'rules/ledger.py': './rules/ledger',
  }),
  ...laid('eess-gherkin', 'packages/gherkin/python/src/eess_gherkin', { [BUILDER]: '.' }),
  ...laid('eess-mermaid', 'packages/mermaid/python/src/eess_mermaid', { [BUILDER]: '.' }),
  // npm's package has an entry point for each two dialects it binds, and none that has them all.
  ...laid('eess-crossvalidate', 'packages/crossvalidate/python/src/eess_crossvalidate', {
    [BUILDER]: '*',
  }),
  ['eess-py', 'packages/py/src/eess_py/_builder.py', (api, from) => emit(api, from)],
  [
    'eess-py',
    'packages/py/src/eess_py/_steps.py',
    (api, from, { kernel }) => emitSteps(api, from, kernel),
  ],
  ['eess-py', 'packages/py/src/eess_py/_elements.py', (api, from) => emitElements(api, from)],
]
const KEYWORDS = new Set([
  'and',
  'or',
  'not',
  'is',
  'in',
  'if',
  'else',
  'for',
  'from',
  'import',
  'class',
  'def',
  'return',
  'with',
  'as',
  'global',
  'lambda',
  'pass',
  'raise',
  'try',
  'while',
  'yield',
  'del',
  'assert',
  'break',
  'continue',
  'except',
  'finally',
  'elif',
  'nonlocal',
  'async',
  'await',
  'None',
  'True',
  'False',
])

/** A description's name in Python's spelling: `doNotResideIn` → `do_not_reside_in`, `and` → `and_`. */
export function snake(name) {
  const s = name
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1_$2')
    .toLowerCase()
  return KEYWORDS.has(s) || KEYWORDS.has(name) ? `${s}_` : s
}

/** Every name of a description a plan spells, and how Python spells it: `resideIn` → `reside_in`. */
export function spellings(api) {
  const names = [
    ...(api.subjects ?? []),
    ...api.classes.flatMap((c) => c.methods.map((m) => m.name)),
    ...api.functions.map((f) => f.name),
    ...(api.reExports ?? []).map((r) => r.name),
  ]
  return new Map(names.map((name) => [name, snake(name)]))
}

/** The vocabulary's words in Python. */
const WORDS = {
  text: 'str',
  glob: 'str',
  folder: 'str',
  moduleName: 'str',
  // Not `Sequence[str]`: a `str` is one, its letters the texts, so `ignore="*.py"` would type-check.
  globs: 'list[str] | tuple[str, ...]',
  folders: 'list[str] | tuple[str, ...]',
  flag: 'bool',
  // The runtime's, which asks the kernel of each as it is written: a pattern is ECMAScript's in every host.
  pattern: 'Pattern',
}

/** A type of the description's vocabulary in Python. */
function pyType(type) {
  if (type.self) return 'Self'
  if (type.class) return type.class.name
  if (type.runtime) return type.runtime
  if (type.oneOf) return `Literal[${type.oneOf.map((v) => JSON.stringify(v)).join(', ')}]`
  if (type.names) return 'str'
  // As `globs` is, and for the same reason.
  if (type.list?.names) return WORDS.globs
  if (type.made) return 'Made'
  if (type.element) return type.element.name
  if (type.value) return `${type.value.name}[${type.value.typeArgs.map(pyType).join(', ')}]`
  if (type.either) return type.either.map(pyType).join(' | ')
  if (type.is && WORDS[type.is]) return WORDS[type.is]
  throw new Error(`emit-python: no Python type for ${JSON.stringify(type)}`)
}

/** The description's names a docstring may quote, as Python spells them (set by `emit`). */
let NAMED = new Map()

const docstring = (doc, indent) => {
  if (!doc) return ''
  const spelt = doc.replace(/`([A-Za-z]+)`/g, (whole, name) =>
    NAMED.has(name) ? `\`${NAMED.get(name)}\`` : whole,
  )
  const lines = spelt.replace(/\\/g, '\\\\').replace(/"""/g, '\\"\\"\\"').split('\n')
  return `${indent}"""${lines.join(`\n${indent}`)}"""\n`
}

/** A keyword-only parameter, absent where it is not given; `None` is given, and refused. */
const keyword = (p) => `${snake(p.name)}: ${pyType(p.type)} = _UNSET`

/**
 * A callable's signature, and what it writes into the plan: `sig`, its parameters, and `args`, the
 * plan's arguments. An `options` parameter is its fields, each a keyword, given as one object; one that
 * is not optional takes at least one of them, so it has an overload for each field, which requires it. A
 * predicate or a condition of the author's own is asked what it is, for a plan writes any that is given.
 * A list of texts before the options (`*names`) makes them keywords by itself.
 */
function shapeOf({ name, params }, subject) {
  const sig = []
  const args = []
  let overloads = []
  for (const p of params) {
    const fields = p.type.options
    if (fields) {
      if (!Array.isArray(fields) || p.by !== 'keyword')
        throw new Error(`emit-python: no shape for the options ${JSON.stringify(p)}`)
      const mine = fields.filter((o) => !o.subjects || o.subjects.includes(subject))
      if (mine.length === 0) continue
      const taken = (o) =>
        o.type.list?.names
          ? `_listed(${JSON.stringify(snake(o.name))}, ${snake(o.name)})`
          : snake(o.name)
      const given = mine
        .map((o) => `${snake(o.name)}=(${JSON.stringify(o.name)}, ${taken(o)})`)
        .join(', ')
      if (p.optional) args.push(`*_given(${given})`)
      else {
        args.push(`_some(${JSON.stringify(snake(name))}, ${given})`)
        const required = (o) => `${snake(o.name)}: ${pyType(o.type)}`
        overloads = mine.map((one) => [
          ...sig,
          '*',
          ...mine.map((o) => (o === one ? required(o) : keyword(o))),
        ])
      }
      sig.push(...(params.some((q) => q.rest) ? [] : ['*']), ...mine.map(keyword))
    } else if (p.rest) {
      sig.push(`*${snake(p.name)}: ${pyType(p.type)}`)
      args.push(`*${snake(p.name)}`)
    } else if (p.optional || p.by === 'keyword') {
      throw new Error(`emit-python: no shape for the parameter ${JSON.stringify(p)}`)
    } else {
      const mine = snake(p.name)
      sig.push(`${mine}: ${pyType(p.type)}`, ...(p.by === 'position' ? ['/'] : []))
      // What a function of Python's own makes is held to its class: a text in its place is refused, with what to write.
      const made = p.type.value?.name ?? (p.type.is === 'pattern' ? WORDS.pattern : undefined)
      args.push(made ? `_Takes(value=${made})(${JSON.stringify(mine)}, ${mine})` : mine)
    }
  }
  return { sig, args, overloads }
}

function emitMethod(c, m, names) {
  const { sig, args, overloads } = shapeOf(m, c.subject)
  const returns = pyType(m.returns)
  if (!m.returns.self && !names.has(returns))
    throw new Error(`emit-python: ${c.name}.${m.name} returns ${returns}, which no class is`)
  // Asked of the project as it is written, where the description says so: what it refuses is raised at the author's line.
  const step = [JSON.stringify(m.name), ...args, ...(m.asked ? ['asked=True'] : [])].join(', ')
  const body = m.returns.self ? `self._step(${step})` : `self._to(${returns}, ${step})`
  const def = (given) => `def ${snake(m.name)}(${['self', ...given].join(', ')}) -> ${returns}:`
  const each = overloads.map((given) => `\n    @overload\n    ${def(given)} ...\n`)
  return `${each.join('')}\n    ${def(sig)}\n${docstring(m.doc, '        ')}        return ${body}\n`
}

function emitClass(c, names) {
  // A class of the description's, or the runtime's (`runtime`), which has the methods marked so: the terminals.
  const base = [
    ...(c.runtime ? [c.runtime] : []),
    ...(c.extends ?? []).map((b) => (b.dialect === 'kernel' ? '_KernelRule' : b.name)),
  ]
  const methods = c.methods.filter((m) => !m.runtime).map((m) => emitMethod(c, m, names))
  return `class ${c.name}(${base.join(', ') || 'Chain'}):\n${docstring(c.doc, '    ')}${methods.join('')}`
}

/** What the runtime makes, `project(…)`: its parameters are the runtime class's own, each by name. */
function emitHook(f) {
  const one = (p) => (p.optional ? keyword(p) : `${snake(p.name)}: ${pyType(p.type)}`)
  const of = (by) => f.params.filter((p) => (p.by === 'keyword') === by).map(one)
  const keywords = of(true)
  const sig = [...of(false), ...(keywords.length ? ['*', ...keywords] : [])]
  const call = f.params.map((p) => `${snake(p.name)}=${snake(p.name)}`).join(', ')
  const runtime = pyType(f.returns)
  return `def ${snake(f.name)}(${sig.join(', ')}) -> ${runtime}:\n${docstring(f.doc, '    ')}    return ${runtime}(${call})\n`
}

/**
 * A function that starts a rule: the first step of its class, judged by the hook, which eess-py's project is. It is
 * asked for its own part of the plan here, so that what is no project (`modules(project)`) fails as Python says it.
 */
function emitEntry(f) {
  const { sig, args: given } = shapeOf(f)
  const args = given.map((a) => (a === 'project' ? 'project.in_plan()' : a))
  const returns = pyType(f.returns)
  return `def ${snake(f.name)}(${sig.join(', ')}) -> ${returns}:\n${docstring(f.doc, '    ')}    return ${returns}._start(project, ${[JSON.stringify(f.name), ...args].join(', ')})\n`
}

/** A function whose call is a value of a plan, `{ name, args }`. */
function emitMade(f) {
  const { sig, args } = shapeOf(f)
  const given = args.length === 1 ? `${args[0]},` : args.join(', ')
  return `def ${snake(f.name)}(${sig.join(', ')}) -> Made:\n${docstring(f.doc, '    ')}    return Made(${JSON.stringify(f.name)}, (${given}))\n`
}

/** Whether a function makes what no plan writes as its call (`each`): eess's runtime has it, and the builder hands it on. */
const ofTheRuntime = (f) => f.role === 'value' && f.returns?.value !== undefined

function emitFunction(f) {
  if (f.role === 'entry' && f.returns?.class) return emitEntry(f)
  if (f.role === 'value' && f.returns?.runtime === 'Made') return emitMade(f)
  if (f.role === 'value' && f.returns?.runtime) return emitHook(f)
  throw new Error(`emit-python: no shape for the function ${f.name} (${f.role})`)
}

/** The names of what every rule has, whatever its dialect, the kernel's `Rule`: its steps, and what each is given. */
const everyRules = (kernel) =>
  layOut(kernel, kernel)
    .api.classes.find((c) => c.name === 'Rule')
    .methods.flatMap((m) => [m, ...m.params, ...(m.options?.fields ?? [])])

/**
 * Every name a finding of eess-py's may quote: what a plan spells, what every rule has of the kernel's, what is
 * re-exported from it, and each parameter and option. A parameter that holds options is written in Python as each of
 * them, so it has no name there.
 */
function quoted(api, kernel) {
  const called = [...api.classes.flatMap((c) => c.methods), ...api.functions]
  const given = called.flatMap((c) => c.params).flatMap((p) => p.type.options ?? [p])
  return [...called, ...everyRules(kernel), ...given, ...(api.reExports ?? [])]
}

/** `SPELLING`: each of these names, and how Python writes it. */
const spellingOfAll = (named) => `SPELLING: dict[str, str] = {
${[...new Set(named.map(({ name }) => name))]
  .sort()
  .map((name) => `    ${JSON.stringify(name)}: ${JSON.stringify(snake(name))},\n`)
  .join('')}}
`

/** `eess._steps`: how Python spells what every rule has, for what the kernel says of a run, which knows no dialect. */
const emitRuleSteps = (
  kernel,
  from,
) => `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""How Python spells each step every rule has, and what each is given, whatever the dialect: what the kernel says of a run of
\`eess check\` names no other."""

${spellingOfAll(everyRules(kernel))}`

/**
 * `eess_py._steps`: the steps whose arguments name what a module defines (`names: "definition"`, or `"class"`), those of
 * them that ask whose base it is (`"class"`), and how the builder spells what a plan names.
 */
export function emitSteps(api, from, kernel) {
  const naming = (...kinds) => {
    const steps = api.classes.flatMap((c) => c.methods)
    const those = steps.filter((m) => m.params.some((p) => kinds.includes(p.type.names)))
    return [...new Set(those.map((m) => m.name))]
      .sort()
      .map((n) => JSON.stringify(n))
      .join(', ')
  }
  // The options of a step that name what a module defines, whichever step has them.
  const fields = api.classes.flatMap((c) =>
    c.methods.flatMap((m) => m.params.map((p) => p.type.options)),
  )
  const listed = fields
    .filter(Array.isArray)
    .flat()
    .filter((o) => o.type.list?.names)
  const options = [...new Set(listed.map((o) => JSON.stringify(o.name)))].sort().join(', ')
  return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""What eess-py's description says of its steps that the runtime reads: the steps whose arguments name
what a module defines, and the options that do, for which the environment reads what the standard library's modules hold
(\`eess_py._environment\`, ADR-026 clause 1); those that ask whose base it is, for which it reads what Python's compiled
classes extend; and how this builder spells what a plan names, which each request
carries, so that a finding names a step as its author wrote it (plan 0686, task 43)."""

DEFINITION_STEPS: frozenset[str] = frozenset({${naming('definition', 'class')}})

DEFINITION_OPTIONS: frozenset[str] = frozenset({${options}})

CLASS_STEPS: frozenset[str] = frozenset({${naming('class')}})

${spellingOfAll(quoted(api, kernel))}`
}

/**
 * `eess_py._elements`: the records the engine hands an author's function (`elements`, `python-elements.mjs`).
 */
export function emitElements(api, from) {
  NAMED = spellings(api)
  const typeOf = (type) => (type.is === 'number' ? 'int' : pyType(type))
  const classes = elementClasses(api, { typeOf, docstring, snake })
  return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""What the engine hands a function a rule's author wrote: a record of each element, as its file writes it."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Literal, Self

__all__ = [${classes
    .map((c) => JSON.stringify(c.name))
    .sort()
    .join(', ')}]


${classes.map((c) => c.text).join('\n\n')}`
}

export function emit(api, from) {
  NAMED = spellings(api)
  // What the author's own steps take, and the element each is asked about.
  const taken = api.classes
    .flatMap((c) => c.methods.flatMap((m) => m.params))
    .flatMap((p) => p.type.value ?? [])
  const elements = taken.flatMap((v) => v.typeArgs.flatMap((t) => t.element?.name ?? []))
  const inScope = (names) => [...new Set(names)].sort().join(', ')
  const names = new Set(api.classes.map((c) => c.name))
  // A class's bases first, then the classes each returns from its methods: Python reads the annotations late.
  const ordered = []
  const placed = new Set()
  const place = (c) => {
    if (placed.has(c.name)) return
    for (const b of c.extends ?? [])
      if (!b.dialect) place(api.classes.find((x) => x.name === b.name))
    placed.add(c.name)
    ordered.push(c)
  }
  api.classes.forEach(place)
  const exported = [
    ...api.functions.map((f) => snake(f.name)),
    ...ordered.map((c) => c.name),
    ...(api.reExports ?? []).map((r) => snake(r.name)),
    'Made',
    'Pattern',
    'Project',
  ]
  return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""${api.dialect}'s Python builder, generated from its description (\`${from}\`): a rule is written as
it reads, \`functions(project(".")).that().reside_in("app/**").should().have_type_hints()\`, and
its plan is what TypeScript's builder would write for it. Each method is typed, so mypy \`--strict\`
and an editor know what may follow it."""

from __future__ import annotations

from typing import Any, Literal, Self, overload

from eess import Rule as _KernelRule
${(api.reExports ?? []).map(({ name }) => `from eess import ${snake(name)} as ${snake(name)}\n`).join('')}
from eess_py._elements import ${inScope(elements)}
from eess_py._runtime import UNSET as _UNSET
from eess_py._runtime import ${inScope(['Chain', 'Made', 'Pattern', 'Project', ...taken.map((v) => v.name), ...api.classes.flatMap((c) => c.runtime ?? [])])}
from eess_py._runtime import Takes as _Takes
${api.functions
  .filter(ofTheRuntime)
  .map(({ name }) => `from eess_py._runtime import ${snake(name)} as ${snake(name)}\n`)
  .join('')}from eess_py._runtime import given as _given
from eess_py._runtime import listed as _listed
from eess_py._runtime import some as _some

__tracebackhide__ = True  # pytest shows the author's line, not a step's

__all__ = [
${[...exported]
  .sort()
  .map((n) => `    ${JSON.stringify(n)},`)
  .join('\n')}
]


${ordered.map((c) => emitClass(c, names)).join('\n\n')}

${api.functions
  .filter((f) => !ofTheRuntime(f))
  .map((f) => emitFunction(f))
  .join('\n\n')}
`
}

// ─── What the case replay writes a rule with (`replay-python.mjs`) ───────────────────────────────────────────

let layoutsRead
/** The description of the kernel and of each dialect laid out for Python, by its name: `{ api, leftOut }`. */
export function layouts() {
  if (!layoutsRead) {
    const read = (dialect) =>
      JSON.parse(readFileSync(join(ROOT, `native/api/${dialect}.json`), 'utf8'))
    const kernel = read('kernel')
    layoutsRead = new Map(
      ['kernel', ...LAID].map((dialect) => [dialect, layOut(read(dialect), kernel)]),
    )
  }
  return layoutsRead
}
/** The dict of eess's a name is, of whichever dialect. */
export const descriptionOf = (name) =>
  [...layouts().values()].flatMap(({ api }) => api.dicts).find((d) => d.name === name)
/** The module an entry point of a dialect is in Python: `./rules/adr` → `eess_md.rules.adr`. */
export const moduleOf = (dialect, entryPoint) =>
  `${dialect === 'kernel' ? 'eess' : dialect.replaceAll('-', '_')}${entryPoint.slice(1).replaceAll('/', '.')}`

/** The names a dialect's package and the kernel's export to an author, as their `__init__.py` write them. */
const exportedBy = ({ dialect }, read) =>
  [dialect, 'kernel'].flatMap((of) => {
    const [, target] = TARGETS.find(([d, file]) => d === of && file.endsWith(`/${BUILDER}`))
    return [...read(target.replace(BUILDER, '__init__.py')).matchAll(/ as (\w+)$/gm)].map(
      (m) => m[1],
    )
  })

/** What each generated file should hold: `[{ target, from, text }]`, from the checked-in descriptions. */
export function generated(read = (file) => readFileSync(join(ROOT, file), 'utf8')) {
  const kernel = JSON.parse(read('native/api/kernel.json'))
  const used = new Set()
  /** One layout for each description, whichever of its files is written. */
  const held = new Map()
  const of = (api) => {
    if (!held.has(api.dialect))
      held.set(api.dialect, new Laid(api, kernel, { snake, used, exported: exportedBy(api, read) }))
    return held.get(api.dialect)
  }
  const files = TARGETS.map(([dialect, target, write]) => {
    const from = `native/api/${dialect}.json`
    return { target, from, text: write(JSON.parse(read(from)), from, { of, kernel }) }
  })
  const stale = [...OWN_WORDS.keys(), ...NAMES_OF_OTHERS.keys()].filter((at) => !used.has(at))
  if (stale.length)
    throw new Error(
      `emit-python: scripts/api/python-words.mjs has words for what no builder shows: ${stale.join(', ')}`,
    )
  const nothing = staleIn([...held.values()].map((laid) => laid.leftOut))
  if (nothing.length)
    throw new Error(
      `emit-python: scripts/api/python-layout.mjs leaves out what no description has: ${nothing.join(', ')}`,
    )
  return files
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const started = Date.now()
  for (const { target, from, text } of generated()) {
    const out = join(ROOT, target)
    const changed = !existsSync(out) || readFileSync(out, 'utf8') !== text
    mkdirSync(dirname(out), { recursive: true })
    if (changed) writeFileSync(out, text)
    console.log(`emit-python: ${target} from ${from}${changed ? ' written' : ''}`)
  }
  console.log(`emit-python: ${Date.now() - started} ms`)
}
