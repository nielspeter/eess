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
 *   npm run generate:api        write each description, then each builder from it
 *   npm run check:api           the gate (`scripts/check-api.mjs`): write each again, fail on a difference
 *
 * **What Python calls each step** is `spellings(api)`: the name in the plan → the name in Python, for
 * every step, function and subject of a description.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { elementClasses } from './python-elements.mjs'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
/** What is generated: `[dialect, the file, its writer]`. */
export const TARGETS = [
  ['eess-py', 'packages/py/src/eess_py/_builder.py', (api, from) => emit(api, from)],
  ['eess-py', 'packages/py/src/eess_py/_steps.py', (api, from) => emitSteps(api, from)],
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

/** A keyword-only parameter, absent where it is not given. */
const keyword = (p) => `${snake(p.name)}: ${pyType(p.type)} | None = None`

/**
 * A callable's signature, and what it writes into the plan: `sig`, its parameters, and `args`, the
 * plan's arguments. An `options` parameter is its fields, each a keyword, given as one object; one that
 * is not optional takes at least one of them, so it has an overload for each field, which requires it. A
 * predicate or a condition of the author's own is asked what it is, for a plan writes any that is given.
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
      const given = mine.map((o) => `${JSON.stringify(o.name)}: ${snake(o.name)}`).join(', ')
      if (p.optional) args.push(`*_given({${given}})`)
      else {
        args.push(`_some(${JSON.stringify(snake(name))}, {${given}})`)
        const required = (o) => `${snake(o.name)}: ${pyType(o.type)}`
        overloads = mine.map((one) => [
          ...sig,
          '*',
          ...mine.map((o) => (o === one ? required(o) : keyword(o))),
        ])
      }
      sig.push('*', ...mine.map(keyword))
    } else if (p.rest) {
      sig.push(`*${snake(p.name)}: ${pyType(p.type)}`)
      args.push(`*${snake(p.name)}`)
    } else if (p.optional || p.by === 'keyword') {
      throw new Error(`emit-python: no shape for the parameter ${JSON.stringify(p)}`)
    } else {
      const mine = snake(p.name)
      sig.push(`${mine}: ${pyType(p.type)}`, ...(p.by === 'position' ? ['/'] : []))
      args.push(
        p.type.value
          ? `_written(${JSON.stringify(snake(name))}, ${p.type.value.name}, ${mine})`
          : mine,
      )
    }
  }
  return { sig, args, overloads }
}

function emitMethod(c, m, names) {
  const { sig, args, overloads } = shapeOf(m, c.subject)
  const returns = pyType(m.returns)
  if (!m.returns.self && !names.has(returns))
    throw new Error(`emit-python: ${c.name}.${m.name} returns ${returns}, which no class is`)
  const step = [JSON.stringify(m.name), ...args].join(', ')
  const body = m.returns.self ? `self._step(${step})` : `self._to(${returns}, ${step})`
  const def = (given) => `def ${snake(m.name)}(${['self', ...given].join(', ')}) -> ${returns}:`
  const each = overloads.map((given) => `\n    @overload\n    ${def(given)} ...\n`)
  return `${each.join('')}\n    ${def(sig)}\n${docstring(m.doc, '        ')}        return ${body}\n`
}

function emitClass(c, names) {
  // A class of the description's, or the runtime's (`runtime`), which has the methods marked so: the terminals.
  const base = c.extends?.length ? c.extends.map((b) => b.name).join(', ') : (c.runtime ?? 'Chain')
  const methods = c.methods.filter((m) => !m.runtime).map((m) => emitMethod(c, m, names))
  return `class ${c.name}(${base}):\n${docstring(c.doc, '    ')}${methods.join('')}`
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

/**
 * Every name a finding may quote, in Python's spelling: what a plan spells, what is re-exported from the kernel, and each
 * parameter and option. A parameter that holds options is written in Python as each of them, so it has no name there.
 */
function spelling(api) {
  const called = [...api.classes.flatMap((c) => c.methods), ...api.functions]
  const given = called.flatMap((c) => c.params).flatMap((p) => p.type.options ?? [p])
  const names = new Map([...spellings(api), ...given.map(({ name }) => [name, snake(name)])])
  return [...names].sort(([a], [b]) => (a < b ? -1 : 1))
}

/**
 * `eess_py._steps`: the steps whose arguments name what a module defines (`names: "definition"`), and
 * how the builder spells what a plan names.
 */
export function emitSteps(api, from) {
  const names = new Set()
  for (const c of api.classes)
    for (const m of c.methods)
      if (m.params.some((p) => p.type.names === 'definition')) names.add(m.name)
  return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""What eess-py's description says of its steps that the runtime reads: the steps whose arguments name
what a module defines, for which the environment reads what the standard library's modules hold
(\`eess_py._environment\`, ADR-026 clause 1); and how this builder spells what a plan names, which each request
carries, so that a finding names a step as its author wrote it (plan 0686, task 43)."""

DEFINITION_STEPS: frozenset[str] = frozenset({${[...names]
    .sort()
    .map((n) => JSON.stringify(n))
    .join(', ')}})

SPELLING: dict[str, str] = {
${spelling(api)
  .map(([name, spelt]) => `    ${JSON.stringify(name)}: ${JSON.stringify(spelt)},`)
  .join('\n')}
}
`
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
  const handedOn = [...(api.reExports ?? []), ...api.functions.filter(ofTheRuntime)]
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
    for (const b of c.extends ?? []) place(api.classes.find((x) => x.name === b.name))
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

${handedOn
  .map(({ name }) => snake(name))
  .sort()
  .map((name) => `from eess import ${name} as ${name}\n`)
  .join('')}
from eess_py._elements import ${inScope(elements)}
from eess_py._runtime import ${inScope(['Chain', 'Made', 'Pattern', 'Project', ...taken.map((v) => v.name), ...api.classes.flatMap((c) => c.runtime ?? [])])}
from eess_py._runtime import given as _given
from eess_py._runtime import some as _some
from eess_py._runtime import written as _written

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

/** What each generated file should hold: `[{ target, from, text }]`, from the checked-in descriptions. */
export function generated(read = (file) => readFileSync(join(ROOT, file), 'utf8')) {
  return TARGETS.map(([dialect, target, write]) => {
    const from = `native/api/${dialect}.json`
    return { target, from, text: write(JSON.parse(read(from)), from) }
  })
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const started = Date.now()
  for (const { target, from, text } of generated()) {
    const out = join(ROOT, target)
    const changed = !existsSync(out) || readFileSync(out, 'utf8') !== text
    if (changed) writeFileSync(out, text)
    console.log(`emit-python: ${target} from ${from}${changed ? ' written' : ''}`)
  }
  console.log(`emit-python: ${Date.now() - started} ms`)
}
