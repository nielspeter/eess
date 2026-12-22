#!/usr/bin/env node
/**
 * The Python emitter of ADR-027 clause 2 (plan 0686, task 81): a dialect's Python builder, written
 * from its description, `native/api/<dialect>.json`. Its first output is eess-py's
 * (`packages/py/src/eess_py/_builder.py`), whose description is its source; no builder method is
 * written by hand. The emitter owns Python's spelling: `snake_case`, a trailing `_` on a keyword
 * (`and_`), keyword-only options, typed for mypy `--strict`; the plan keeps the description's names.
 * What it stands on is the runtime, written by hand once (`eess_py._runtime`).
 *
 *   node scripts/api/emit-python.mjs [--check]
 *
 * `--check` writes nothing and exits 1 where the checked-in builder differs from what it writes
 * (task 76 makes it a gate).
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..')
const TARGETS = [
  ['eess-py', 'packages/py/src/eess_py/_builder.py', (api, from) => emit(api, from)],
  ['eess-py', 'packages/py/src/eess_py/_steps.py', (api, from) => emitSteps(api, from)],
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

const SIMPLE = {
  text: 'str',
  glob: 'str',
  folder: 'str',
  moduleName: 'str',
  name: 'str',
  // Not `Sequence[str]`: a `str` is one, its letters the texts, so `ignore="*.py"` would type-check.
  globs: 'list[str] | tuple[str, ...]',
  folders: 'list[str] | tuple[str, ...]',
}

/** A vocabulary type in Python. */
function pyType(type) {
  if (typeof type === 'object' && type !== null && Array.isArray(type.oneOf)) {
    return `Literal[${type.oneOf.map((v) => JSON.stringify(v)).join(', ')}]`
  }
  if (typeof type === 'string' && SIMPLE[type]) return SIMPLE[type]
  if (typeof type === 'string' && /^[A-Z]/.test(type)) return type
  throw new Error(`emit-python: no Python type for ${JSON.stringify(type)}`)
}

/** An option of a step in steps.json's vocabulary, in Python. */
function optionType(takes) {
  if (takes === 'flag') return 'bool'
  if (typeof takes === 'object' && Array.isArray(takes.oneOf)) return pyType(takes)
  throw new Error(`emit-python: no Python type for the option ${JSON.stringify(takes)}`)
}

/** The description's names a docstring may quote, written as Python spells them (set by `emit`). */
let NAMED = new Set()

const docstring = (doc, indent) => {
  if (!doc) return ''
  const spelt = doc.replace(/`([A-Za-z]+)`/g, (whole, name) =>
    NAMED.has(name) ? `\`${snake(name)}\`` : whole,
  )
  const lines = spelt.replace(/\\/g, '\\\\').replace(/"""/g, '\\"\\"\\"').split('\n')
  return `${indent}"""${lines.join(`\n${indent}`)}"""\n`
}

/** A method's parameters, its plan arguments, and its signature, from steps.json's `args` or the vocabulary's `params`. */
function shapeOf(method, subject) {
  const sig = ['self']
  let call = ''
  const args = method.args
  if (args !== undefined) {
    if (args === 'none') return { sig, call }
    if (args === 'glob') return { sig: [...sig, 'glob: str', '/'], call: ', glob' }
    // At least one, as the engine reads both (`plan.rs`): with none, the call is a type error.
    if (args.names)
      return { sig: [...sig, 'name: str', '/', '*names: str'], call: ', name, *names' }
    if (args.madeValues)
      return { sig: [...sig, 'target: Made', '/', '*targets: Made'], call: ', target, *targets' }
    if (args.options) {
      const mine = args.options.filter((o) => !o.subjects || o.subjects.includes(subject))
      if (mine.length === 0) return { sig, call }
      const params = mine.map((o) => `${snake(o.name)}: ${optionType(o.takes)} | None = None`)
      const dict = mine.map((o) => `${JSON.stringify(o.name)}: ${snake(o.name)}`).join(', ')
      return { sig: [...sig, '*', ...params], call: `, *_given({${dict}})` }
    }
    throw new Error(`emit-python: no shape for the arguments ${JSON.stringify(args)}`)
  }
  const params = method.params ?? []
  if (method.options) {
    // One object, which the engine wants given: at least one of its keywords, so an overload for each, which requires it.
    const optional = (p) => `${snake(p.name)}: ${pyType(p.type)} | None = None`
    const overloads = params.map((one) => [
      ...sig,
      '*',
      ...params.map((p) => (p === one ? `${snake(p.name)}: ${pyType(p.type)}` : optional(p))),
    ])
    const dict = params.map((p) => `${JSON.stringify(p.name)}: ${snake(p.name)}`).join(', ')
    return {
      sig: [...sig, '*', ...params.map(optional)],
      call: `, _some(${JSON.stringify(snake(method.name))}, {${dict}})`,
      overloads,
    }
  }
  for (const p of params) {
    if (p.rest) {
      if (sig.length > 1) sig.push('/')
      sig.push(`*${snake(p.name)}: ${pyType(p.type)}`)
      call += `, *${snake(p.name)}`
    } else {
      sig.push(`${snake(p.name)}: ${pyType(p.type)}`)
      call += `, ${snake(p.name)}`
    }
  }
  return { sig, call }
}

function emitClass(c, names) {
  // A class of the description's, or the runtime's (`runtime`): the rules' terminals are the runtime's.
  const base = c.extends?.length ? c.extends.join(', ') : (c.runtime ?? 'Chain')
  let out = `class ${c.name}(${base}):\n${docstring(c.doc, '    ')}`
  for (const m of c.methods) {
    const { sig, call, overloads = [] } = shapeOf(m, c.subject)
    const returns = m.returns === 'Self' ? 'Self' : m.returns
    if (m.returns !== 'Self' && !names.has(m.returns))
      throw new Error(`emit-python: ${c.name}.${m.name} returns ${m.returns}, which no class is`)
    const body =
      m.returns === 'Self'
        ? `return self._step(${JSON.stringify(m.name)}${call})`
        : `return self._to(${m.returns}, ${JSON.stringify(m.name)}${call})`
    for (const o of overloads)
      out += `\n    @overload\n    def ${snake(m.name)}(${o.join(', ')}) -> ${returns}: ...\n`
    out += `\n    def ${snake(m.name)}(${sig.join(', ')}) -> ${returns}:\n${docstring(m.doc, '        ')}        ${body}\n`
  }
  return out
}

function emitEntry(e, subjects) {
  if (e.returns === 'Project') {
    const params = e.params.map((p, i) => {
      const t = `${pyType(p.type)} | None = None`
      return { text: `${snake(p.name)}: ${t}`, keyword: p.keyword, name: snake(p.name), i }
    })
    const positional = params.filter((p) => !p.keyword).map((p) => p.text)
    const keyword = params.filter((p) => p.keyword).map((p) => p.text)
    const sig = [...positional, ...(keyword.length ? ['*', ...keyword] : [])]
    const call = params.map((p) => `${p.name}=${p.name}`).join(', ')
    return `def ${snake(e.name)}(${sig.join(', ')}) -> Project:\n${docstring(e.doc, '    ')}    return Project(${call})\n`
  }
  if (subjects.has(e.name)) {
    return `def ${snake(e.name)}(project: Project) -> ${e.returns}:\n${docstring(e.doc, '    ')}    return ${e.returns}._start(${JSON.stringify(e.name)}, project)\n`
  }
  throw new Error(`emit-python: no shape for the entry ${e.name}`)
}

function emitRecorded(r) {
  const { sig, call } = shapeOf({ params: r.params }, undefined)
  const params = sig.slice(1).join(', ')
  return `def ${snake(r.name)}(${params}) -> Made:\n${docstring(r.doc, '    ')}    return Made(${JSON.stringify(r.name)}, (${call.slice(2)}${call.split(',').length === 2 ? ',' : ''}))\n`
}

/** The steps whose arguments name what a module defines (`names: "definition"`): `eess_py._steps`. */
export function emitSteps(api, from) {
  const names = new Set()
  for (const c of api.classes)
    for (const m of c.methods) if (m.args?.names === 'definition') names.add(m.name)
  return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""What eess-py's description says of its steps that the runtime reads: the steps whose arguments name
what a module defines, for which the environment reads what the standard library's modules hold
(\`eess_py._environment\`, ADR-026 clause 1)."""

DEFINITION_STEPS: frozenset[str] = frozenset({${[...names]
    .sort()
    .map((n) => JSON.stringify(n))
    .join(', ')}})
`
}

export function emit(api, from) {
  NAMED = new Set([
    ...(api.subjects ?? []),
    ...api.classes.flatMap((c) => c.methods.map((m) => m.name)),
    ...api.entries.map((e) => e.name),
    ...api.recorded.map((r) => r.name),
  ])
  const names = new Set(api.classes.map((c) => c.name))
  const subjects = new Set(api.subjects ?? [])
  // A class's bases first, then the classes each returns from its methods: Python reads the annotations late.
  const ordered = []
  const placed = new Set()
  const place = (c) => {
    if (placed.has(c.name)) return
    for (const b of c.extends ?? []) place(api.classes.find((x) => x.name === b))
    placed.add(c.name)
    ordered.push(c)
  }
  api.classes.forEach(place)
  const exported = [
    ...api.entries.map((e) => snake(e.name)),
    ...api.recorded.map((r) => snake(r.name)),
    ...ordered.map((c) => c.name),
    'Made',
    'Project',
  ]
  return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""${api.dialect}'s Python builder, generated from its description (\`${from}\`): a rule is written as
it reads, \`functions(project(".")).that().reside_in("app/**").should().have_type_hints()\`, and
its plan is what TypeScript's builder would write for it. Each method is typed, so mypy \`--strict\`
and an editor know what may follow it."""

from __future__ import annotations

from typing import Any, Literal, Self, overload

from eess_py._runtime import ${['Chain', 'Made', 'Project', ...new Set(api.classes.map((c) => c.runtime).filter(Boolean))].sort().join(', ')}

__tracebackhide__ = True  # pytest shows the author's line, not a step's

__all__ = [
${[...exported]
  .sort()
  .map((n) => `    ${JSON.stringify(n)},`)
  .join('\n')}
]


def _given(options: dict[str, Any]) -> tuple[dict[str, Any], ...]:
    """The options given, as one argument, or none where none is: an option left out is absent."""
    given = {k: v for k, v in options.items() if v is not None}
    return (given,) if given else ()


def _some(step: str, options: dict[str, Any]) -> dict[str, Any]:
    """The options given, of which the step takes at least one."""
    given = _given(options)
    if not given:
        raise TypeError(f"{step}() takes at least one of {', '.join(options)}, by name")
    return given[0]


${ordered.map((c) => emitClass(c, names)).join('\n\n')}

${api.entries.map((e) => emitEntry(e, subjects)).join('\n\n')}

${api.recorded.map((r) => emitRecorded(r)).join('\n\n')}
`
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const check = process.argv.includes('--check')
  let differs = 0
  for (const [dialect, target, write] of TARGETS) {
    const started = Date.now()
    const from = `native/api/${dialect}.json`
    const api = JSON.parse(readFileSync(join(ROOT, from), 'utf8'))
    const text = write(api, from)
    const out = join(ROOT, target)
    const before = existsSync(out) ? readFileSync(out, 'utf8') : ''
    if (before !== text) {
      differs++
      if (!check) writeFileSync(out, text)
    }
    console.log(
      `emit-python: ${target} from ${from}: ${api.classes.length} classes, ${api.classes.reduce((n, c) => n + c.methods.length, 0)} methods, ${api.entries.length + api.recorded.length} functions in ${Date.now() - started} ms${before !== text ? (check ? ' DIFFERS' : ' written') : ''}`,
    )
  }
  if (check && differs) process.exit(1)
}
