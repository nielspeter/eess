/**
 * Python's builder of a dialect whose builders are TypeScript's, and of the kernel, written from its description as
 * `python-layout.mjs` lays it out (ADR-027 clause 2; plan 0686, task 82). `emit-python.mjs` names the files, and writes
 * eess-py's, whose description is laid out by hand.
 *
 * What a method is given goes to the runtime as the author gave it: a table of the options (`_Shape`) says how the plan
 * names each and what it takes, so that one misspelt, or of another form, is
 * refused at the author's line whether or not a type checker reads the file.
 */
import { elementClasses } from './python-elements.mjs'
import { layOut } from './python-layout.mjs'
import { pythonDoc } from './python-words.mjs'

/** A class as an annotation names it: with the types of what it is of, where it has them (`Correspondence[L, R]`). */
const of = ({ name, generics }) => (generics?.length ? `${name}[${generics.join(', ')}]` : name)

/** The kernel's functions that make no call of a plan, so that they are the runtime's, written by hand. */
const BY_HAND = ['defineCondition', 'definePredicate']
/** The words of an option that Python says otherwise, each with TypeScript's: an exception is raised. */
const OTHERWISE = new Map([['throw', 'raise']])
/** A word of an option as Python has it. */
export const wordOf = (word) => OTHERWISE.get(word) ?? word
/** The names of a description's types that say TypeScript's, or another thing than theirs, and Python's for them. */
const RENAMED = new Map([
  ['ArchViolation', 'Finding'],
  // eess-mermaid's: a diagram, and a class drawn in it.
  ['ArchProject', 'Diagram'],
  ['ArchClass', 'DiagramClass'],
])
const named = (name) => RENAMED.get(name) ?? name

const quoted = (text) => JSON.stringify(text)
const listOf = (items) => `[\n${items.map((i) => `    ${quoted(i)},\n`).join('')}]`

export class Laid {
  #api
  #snake
  #names = new Map()
  #used
  #isKernel
  /** The type parameters of the callable being written that stand in what it gives alone: any element, `object`. */
  #any = new Set()

  /** The kernel's dicts that its own builder writes, each by its name to the shape it is of; none in the kernel's. */
  #kernels
  /** Every name an author has: what the package and `eess` export, a step, an option, an argument, a word of one. */
  #known

  /**
   * `snake`: Python's spelling. `used` is told of each doc of Python's own that was shown. `exported`: the names the
   * package's `__init__.py` and the kernel's give an author beside those written here.
   */
  constructor(api, kernel, { snake, used = new Set(), exported = [] }) {
    const { api: laid, leftOut } = layOut(api, kernel)
    this.#known = new Set([
      ...PYTHON,
      ...exported,
      ...[laid, layOut(kernel, kernel).api].flatMap((of) => namesOf(of, snake)),
    ])
    this.#api = laid
    // A dict of the kernel's own description that its builder writes (`SelectionDict`) is `eess`'s in every dialect.
    this.#kernels =
      api.dialect === kernel.dialect
        ? new Map()
        : new Map(
            layOut(kernel, kernel)
              .api.dicts.filter((d) => typeof d.of === 'string')
              .map((d) => [d.name, d.of]),
          )
    this.leftOut = leftOut
    this.#snake = snake
    this.#used = used
    this.#isKernel = api.dialect === kernel.dialect
    for (const { classes, functions, options, elements = [] } of [api, kernel])
      for (const { name } of [
        ...functions,
        ...classes.flatMap((c) => c.methods),
        ...[...options, ...elements].flatMap((o) => o.fields),
      ])
        // `and`, `not` and `is` are English in a doc; what else a keyword takes a `_` for is a call.
        this.#names.set(name, snake(name))
  }

  // ─── Its words ────────────────────────────────────────────────────────────────────────────────────────────

  #faults = []
  #doc = (at, doc) =>
    pythonDoc(at, doc, {
      names: this.#names,
      known: this.#known,
      used: this.#used,
      faults: this.#faults,
    })

  #docstring(text, indent, more = []) {
    if (!text && more.length === 0) return ''
    const lines = [text, ...more]
      .filter((l) => l !== undefined)
      .flatMap((l) => l.split('\n'))
      .map((l) => l.replace(/\\/g, '\\\\').replace(/"""/g, '\\"\\"\\"'))
    // A text that ends in a quote would end the docstring.
    if (lines.at(-1).endsWith('"')) lines.push('')
    return `${indent}"""${lines.map((l, i) => (i && l ? `${indent}${l}` : l)).join('\n')}"""\n`.replace(
      /\n"""\n$/,
      `\n${indent}"""\n`,
    )
  }

  // ─── Its types ────────────────────────────────────────────────────────────────────────────────────────────

  /** A type in Python; `given` by the author, or else handed to a function of theirs, or taken from it. */
  #type(type, given = true) {
    if (type.union) return type.union.name
    if (type.either) {
      // `None` last, as Python writes it.
      const last = (t) => Number(t.is === 'nothing')
      const each = type.either.toSorted((a, b) => last(a) - last(b))
      return [...new Set(each.map((t) => this.#type(t, given)))].join(' | ')
    }
    if (type.value) return `${named(type.value.name)}${this.#args(type.value.typeArgs)}`
    if (type.dict) return `${type.dict.name}${this.#args(type.dict.typeArgs)}`
    if (type.element) return named(type.element.name)
    if (type.typeParam) return this.#any.has(type.typeParam) ? 'object' : type.typeParam
    if (type.oneOf)
      return `Literal[${type.oneOf.map((w) => quoted(OTHERWISE.get(w) ?? w)).join(', ')}]`
    if (type.map) return `Mapping[str, ${this.#type(type.map.values, given)}]`
    if (type.function) {
      const { params, returns } = type.function
      return `Callable[[${params.map((p) => this.#type(p.type, false)).join(', ')}], ${this.#type(returns, false)}]`
    }
    if (type.list) {
      const item = this.#type(type.list, given)
      // Not `Sequence[str]`: a `str` is one, its letters the texts.
      if (!given) return `list[${item}]`
      return /\bstr\b|Literal/.test(item)
        ? `list[${item}] | tuple[${item}, ...]`
        : `Sequence[${item}]`
    }
    const word = {
      text: 'str',
      number: 'int',
      flag: 'bool',
      pattern: 'Pattern',
      nothing: 'None',
      anything: 'object',
    }[type.is]
    if (word === undefined)
      throw new Error(`emit-python: no Python type for ${JSON.stringify(type)}`)
    return word
  }

  #args = (typeArgs) =>
    typeArgs?.length ? `[${typeArgs.map((t) => this.#type(t)).join(', ')}]` : ''

  /** What the runtime holds an argument of a type to (`_Takes`), as an expression; `filled`: never to an empty one. */
  #takes(type, filled = false) {
    const each = type.either ?? [type]
    if (type.typeParam) return '_referred'
    if (each.length === 1 && PLAIN[type.is]) return PLAIN[type.is]
    if (type.oneOf) return this.#oneOf(type.oneOf)
    if (type.dict) return `_${type.dict.name}`
    const values = each.filter((t) => t.value || t.is === 'pattern').map(valueName)
    const asks = {
      value: values.length > 1 ? `(${values.join(', ')})` : values[0],
    }
    for (const t of each)
      if (t.value || t.is === 'pattern') continue
      else if (t.oneOf) asks.text = this.#oneOf(t.oneOf)
      else if (t.list) asks.listed = this.#takes(t.list)
      else if (t.map) asks.mapped = this.#takes(t.map.values)
      else if (t.dict) asks.shape = `_${t.dict.name}`
      else if (t.function) asks.called = 'True'
      else if (PLAIN[t.is]) asks[t.is] = 'True'
      else throw new Error(`emit-python: nothing holds an argument to ${JSON.stringify(t)}`)
    if (filled) asks.filled = 'True'
    const said = Object.entries(asks).filter(([, ask]) => ask !== undefined)
    return `_Takes(${said.map(([how, ask]) => `${how}=${ask}`).join(', ')})`
  }

  #oneOf = (words) => {
    const own = words.filter((w) => !OTHERWISE.has(w)).map(quoted)
    const others = words
      .filter((w) => OTHERWISE.has(w))
      .map((w) => `${OTHERWISE.get(w)}_=${quoted(w)}`)
    return `_OneOf(${[...own, ...others].join(', ')})`
  }

  // ─── The calls ────────────────────────────────────────────────────────────────────────────────────────────

  #parameter = (name, type) => `${this.#snake(name)}: ${this.#type(type)}`
  /** One its author may leave out: `None` is given, and refused. */
  #optional = (name, type) => `${this.#parameter(name, type)} = _UNSET`

  /** What a callable takes and gives its step: the signatures, one for each option where it needs one of them, and the arguments. */
  #call({ name, params, options, named }) {
    const placed = params.map((p) =>
      p.rest
        ? `*${this.#parameter(p.name, p.type)}`
        : p.optional
          ? this.#optional(p.name, p.type)
          : this.#parameter(p.name, p.type),
    )
    if (params.length && !params.at(-1).rest && !named) placed.push('/')
    if (params.length > 1 && params.at(-1).rest) placed.splice(-1, 0, '/')
    const args = params.map((p) => {
      const own = this.#snake(p.name)
      const takes = this.#takes(p.type)
      if (p.rest) return `*[${takes}(${quoted(own)}, each) for each in ${own}]`
      if (p.optional || p.askedByType) return `*_there(${takes}, ${quoted(own)}, ${own})`
      return `${takes}(${quoted(own)}, ${own})`
    })
    if (!options) return { signatures: [placed], args }
    const [needed, others] = [
      options.fields.filter((f) => !f.optional),
      options.fields.filter((f) => f.optional),
    ]
    const signature = (one) => [
      ...placed,
      ...(params.at(-1)?.rest ? [] : ['*']),
      ...[...needed, ...others].map((f) =>
        f === one || !f.optional ? this.#parameter(f.name, f.type) : this.#optional(f.name, f.type),
      ),
    ]
    const given = [...needed, ...others]
      .map((f) => `${this.#snake(f.name)}=${this.#snake(f.name)}`)
      .join(', ')
    const table = `_${this.#tableOf(options)}`
    const some = !options.optional && needed.length === 0
    args.push(
      some ? `${table}.some(${quoted(this.#snake(name))}, ${given})` : `*${table}.given(${given})`,
    )
    return { signatures: [signature(), ...(some ? options.fields.map(signature) : [])], args }
  }

  #tables = new Map()
  /** The table of a callable's options, by the name of their shape, which several may share. */
  #tableOf({ of, fields }) {
    const key = JSON.stringify(of)
    if (!this.#tables.has(key))
      this.#tables.set(key, {
        name: typeof of === 'string' ? of : `Options${this.#tables.size}`,
        fields,
      })
    return this.#tables.get(key).name
  }

  #callable(m, { indent = '', self = false, returns, body }) {
    const generics = (m.typeParams ?? []).map((t) => t.name).filter((t) => !this.#any.has(t))
    const { signatures, args } = this.#call(m)
    const def = (sig) =>
      `${indent}def ${this.#snake(m.name)}${generics.length ? `[${generics.join(', ')}]` : ''}(${[...(self ? ['self'] : []), ...sig].join(', ')}) -> ${returns}:`
    const [whole, ...overloads] = signatures
    const said = m.options?.fields.flatMap((f) => {
      return [`- \`${this.#snake(f.name)}\`: ${onOneLine(this.#doc(f.at, f.doc))}`]
    })
    const doc = this.#docstring(this.#doc(m.at, m.doc), `${indent}    `, said ?? [])
    return [
      ...overloads.map((sig) => `${indent}@overload\n${def(sig)} ...\n`),
      `${def(whole)}\n${doc}${indent}    return ${body(args)}\n`,
    ].join('\n')
  }

  /** A step's call of the runtime: the dialect's engine is asked of it where the description says TypeScript's builder asks. */
  #step = (of, { name, asked }, args) =>
    `${of}${[quoted(name), ...args, ...(asked ? ['asked=True'] : [])].join(', ')})`

  #method(m) {
    if (m.returns.selection)
      // The runtime's: it asks the dialect's engine what the filters admit, and hands the records back.
      return this.#callable(m, {
        indent: '    ',
        self: true,
        returns: `SelectionDict[${this.#type(m.returns.selection)}]`,
        body: (args) => `self._selected(${args.join(', ')})`,
      })
    const returns = m.returns.self ? 'Self' : m.returns.class.name
    return this.#callable(m, {
      indent: '    ',
      self: true,
      returns: m.returns.self ? returns : of(m.returns.class),
      body: (args) => this.#step(m.returns.self ? 'self._step(' : `self._to(${returns}, `, m, args),
    })
  }

  #class(c) {
    const base = c.extends?.map(of).join(', ') ?? c.runtime ?? 'Chain'
    const doc = this.#docstring(this.#doc(c.at, c.doc), '    ')
    return `class ${of(c)}(${base}):\n${doc}${c.methods.map((m) => `\n${this.#method(m)}`).join('')}`
  }

  #function(f) {
    if (f.role !== 'entry' && f.plan.name !== f.name)
      throw new Error(`emit-python: ${f.name}() is ${f.plan.name}() in a plan`)
    // A type parameter that stands in the answer alone: `in_documents(p)` is a predicate of any element.
    const free = (f.typeParams ?? [])
      .map((t) => t.name)
      .filter((t) => !JSON.stringify([f.params, f.options]).includes(`{"typeParam":"${t}"}`))
    this.#any = new Set(free)
    try {
      const call = (args, made = '_Made') =>
        `${made}(${quoted(f.name)}, (${args
          .map((a) => `${a}, `)
          .join('')
          .trimEnd()})${f.plan.from === undefined ? '' : `, ${quoted(f.plan.from)}`})`
      if (f.role === 'entry') {
        if (f.plan.from !== this.#api.package)
          throw new Error(`emit-python: ${f.name}() starts a rule from ${f.plan.from}`)
        const { name } = f.returns.class
        return this.#callable(f, {
          returns: of(f.returns.class),
          body: (args) => this.#step(`${name}._start(_HOOK, `, f, args),
        })
      }
      if (f.role === 'preset')
        return this.#callable(f, {
          returns: 'Receipt',
          body: (args) => `_HOOK.preset(${call(args)})`,
        })
      const returns = this.#type(f.returns)
      const taken = (made) => (f.asked ? `_HOOK.taken(${made})` : made)
      if (f.returns.function)
        return this.#callable(f, { returns, body: (args) => taken(call(args, '_MadeFunction')) })
      const written = this.#callable(f, {
        returns,
        body: (args) => `${named(f.returns.value.name)}(${taken(call(args))})`,
      })
      return `${written}${this.#askedByType(f)}`
    } finally {
      this.#any = new Set()
    }
  }

  /** The defaults of the last parameters, where the type asks for one and the call does not: no signature says the two at once. */
  #askedByType({ name, params }) {
    const asked = params.filter((p) => p.askedByType).map((p) => `\`${this.#snake(p.name)}\``)
    if (asked.length === 0) return ''
    if (params.slice(-asked.length).some((p) => !p.askedByType))
      throw new Error(
        `emit-python: ${name}() is asked for one by its type, and for a later one by its call`,
      )
    return `

# Its type asks for ${asked.join(' and ')}, and a call without runs, as in TypeScript: the engine tells its author what is missing.
${this.#snake(name)}.__defaults__ = (${asked.map(() => '_UNSET,').join(' ')})
`
  }

  /** A function of a project no Python author has: whatever it is given, why it is not judged, and where it is. */
  #refusal({ name }) {
    const own = this.#snake(name)
    return `def ${own}(*_: object, **__: object) -> NoReturn:
    """Refused by name: ${OF_A_PROJECT}."""
    __tracebackhide__ = True
    raise Refused(${quoted(own)}, "rule-kind-not-ported", ${quoted(OF_A_PROJECT)})
`
  }

  // ─── The dicts and the tables ─────────────────────────────────────────────────────────────────────────────

  #dict(d) {
    // Each key's doc in the class's docstring, as a step's options are in its own: an editor shows no `#:` comment.
    const said = d.fields.map(
      (f) => `- \`${this.#key(f.name)}\`: ${onOneLine(this.#doc(f.at, f.doc))}`,
    )
    const fields = d.fields.map((f) => {
      const type = this.#type(f.type)
      return `    ${this.#key(f.name)}: ${f.optional ? `NotRequired[${type}]` : type}\n`
    })
    const generics = d.typeParams?.length ? `[${d.typeParams.map((t) => t.name).join(', ')}]` : ''
    const doc = this.#doc(d.at, d.doc)
    return `class ${d.name}${generics}(TypedDict):\n${this.#docstring(`${doc} A dict whose keys are eess's.`, '    ', said)}\n${fields.join('')}`
  }

  /** A type an author writes a value of by one of its dicts. */
  #union = ({ name, at, dicts }) =>
    `#: ${onOneLine(this.#doc(at))}\ntype ${name} = ${dicts.join(' | ')}\n`

  /** What a function of the author's is given: a class of each, so that a type checker tells one element from another. */
  #elements() {
    const said = (one, at) => ({ ...one, doc: this.#doc(at, one.doc) })
    const whole = (one) => ({ ...one, doc: /[.!?)`]$/.test(one.doc) ? one.doc : `${one.doc}.` })
    const elements = this.#api.elements?.map((e) => ({
      ...whole(said(e, e.name)),
      fields: e.fields.map((f) => said(f, `${e.name}.${f.name}`)),
    }))
    return elementClasses(
      { ...this.#api, elements },
      {
        typeOf: (type) => this.#type(type, false),
        docstring: (doc, indent) => this.#docstring(doc, indent),
        snake: (name) => this.#snake(name),
        named,
        absent: true,
        unread: (name) => UNREAD.has(name),
        docOf: (name) =>
          `${this.#doc(name)}, as a function of your own is given it. ${UNTYPED_FIELDS}`,
      },
    )
  }

  #key(name) {
    const key = this.#snake(name)
    if (key.endsWith('_'))
      throw new Error(`emit-python: a key of a dict is ${name}, a keyword of Python's`)
    return key
  }

  #table(name, fields) {
    const each = fields.map((f) => {
      return `    ${quoted(this.#snake(f.name))}: (${quoted(f.name)}, ${this.#takes(f.type, f.filled)}),\n`
    })
    const needs = fields.filter((f) => !f.optional).map((f) => quoted(this.#snake(f.name)))
    return `_${name} = _Shape({\n${each.join('')}}${needs.length ? `, needs=[${needs.join(', ')}]` : ''})\n`
  }

  /**
   * The dicts a value of these types holds, each after those within it; `given`: those an author gives a call, less what
   * a function of theirs is given and answers.
   */
  #dictsOf(types, { given = false } = {}) {
    const found = new Set()
    const walk = (v) => {
      if (typeof v !== 'object' || v === null || (given && v.function)) return
      if (v.dict) {
        const d = this.#api.dicts.find((x) => x.name === v.dict.name)
        if (!found.has(d)) {
          d.fields.forEach((f) => walk(f.type))
          found.add(d)
        }
      }
      Object.values(v).forEach(walk)
    }
    types.forEach(walk)
    return [...found]
  }

  // ─── A file ───────────────────────────────────────────────────────────────────────────────────────────────

  /** The builder of one entry point of the package (`.`, `./rules/adr`), or of all it has (`*`): a whole Python file. */
  file(from, entryPoint = '.') {
    const all = entryPoint === '*'
    const root = all || entryPoint === '.'
    this.#tables = new Map()
    const functions = this.#api.functions.filter((f) => all || f.entryPoint === entryPoint)
    const classes = root ? this.#api.classes : []
    const written = functions.filter((f) => !(this.#isKernel && BY_HAND.includes(f.name)))
    const refused = root ? this.#api.refused : []
    const callables = [...functions, ...classes.flatMap((c) => c.methods)]
    const types = callables.flatMap((c) =>
      [...c.params, ...(c.options?.fields ?? [])].map((p) => p.type),
    )
    const dicts = this.#dictsOf(types).filter((d) => this.#kernels.get(d.name) !== d.of)
    const unions = this.#api.unions.filter((u) => dicts.some((d) => u.dicts.includes(d.name)))
    const elements = root ? this.#elements() : []
    const text = [
      ...classes.map((c) => this.#class(c)),
      ...written.map((f) => this.#function(f)),
      ...refused.map((f) => this.#refusal(f)),
    ].join('\n\n')
    const shapes = [
      ...this.#dictsOf(types, { given: true }).map((d) => this.#table(d.name, d.fields)),
      ...[...this.#tables.values()].map(({ name, fields }) => this.#table(name, fields)),
    ].join('\n')
    const kinds = [
      ...elements.map((e) => e.text),
      ...dicts.map((d) => this.#dict(d)),
      ...unions.map(this.#union),
    ].join('\n\n')
    const exported = [
      ...classes.map((c) => c.name),
      ...[...written, ...refused].map((f) => this.#snake(f.name)),
      ...dicts.map((d) => d.name),
      ...unions.map((u) => u.name),
      ...elements.map((e) => e.name),
    ].sort()
    const body = [kinds, shapes, text].filter(Boolean).join('\n\n')
    if (this.#faults.length)
      throw new Error(
        `emit-python: a doc no Python author reads, each to be given words of its own in scripts/api/python-words.mjs:\n  ${[...new Set(this.#faults)].join('\n  ')}`,
      )
    return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""${this.#about(root)}"""

from __future__ import annotations

${this.#imports(body, exported)}

__tracebackhide__ = True  # pytest shows the author's line, not a step's

__all__ = ${listOf(exported)}


${body}`
  }

  #about(root) {
    if (this.#isKernel)
      return `What every rule of every dialect is written with in Python: the steps after its condition, and the predicates of predicates.`
    if (root)
      return `${this.#api.dialect} in Python: a rule is written as it reads, and its plan is the one TypeScript's builder writes.`
    return `${this.#api.dialect}'s presets in Python: each judges when it is called.`
  }

  /** Each element of `another` dialect's a function here is given, by its name. */
  elements(another) {
    const found = new Set()
    JSON.stringify(this.#api, (k, v) => {
      if (k === 'element' && v?.name && v.dialect === another) found.add(v.name)
      return v
    })
    return [...found].sort()
  }

  /** The imports the text uses, and no other. */
  #imports(text, exported) {
    const uses = (name) => new RegExp(`(?<![\\w."])${name}(?!\\w)`).test(text)
    const from = (module, names) => {
      const used = names.filter(([name, as = name]) => uses(as) && !exported.includes(name))
      return used.length
        ? `from ${module} import ${used.map(([name, as]) => (as ? `${name} as ${as}` : name)).join(', ')}`
        : ''
    }
    const own = (names) => names.map((n) => [n])
    // A doc says the word too, where no code of the file does.
    const any = this.#api.elements ? ['Any'] : []
    const as = (names) => names.map((n) => [n, `_${n}`])
    const lines = [
      [
        from('collections.abc', own(['Callable', 'Mapping', 'Sequence'])),
        from('dataclasses', own(['dataclass'])),
        from(
          'typing',
          own([...any, 'Literal', 'NoReturn', 'NotRequired', 'Self', 'TypedDict', 'overload']),
        ),
      ],
      this.#isKernel
        ? [
            from('eess._runtime', own(['Chain', 'Pattern', 'Terminals'])),
            from('eess._runtime', as(['Made', 'UNSET'])),
            from('eess._kernel', [['HOOK', '_HOOK']]),
            from('eess._values', own(['Predicate', 'SilentExclusion'])),
            from('eess._values', as(RUNTIME)),
          ]
        : [
            from(
              'eess',
              own([
                ...['Condition', 'Finding', 'Pattern', 'Predicate', 'Receipt', 'Refused', 'Rule'],
                ...this.#kernels.keys(),
              ]),
            ),
            from('eess.internal', own(['Chain', 'seen_in_part'])),
            from('eess.internal', as(['Made', 'UNSET', ...RUNTIME])),
          ],
      this.#isKernel
        ? []
        : [
            from(`${this.#api.dialect.replaceAll('-', '_')}._runtime`, own(this.#values())),
            from(`${this.#api.dialect.replaceAll('-', '_')}._runtime`, [['HOOK', '_HOOK']]),
          ],
      this.#others().map((dialect) =>
        from(dialect.replaceAll('-', '_'), own(this.elements(dialect).map(named))),
      ),
    ]
    return lines
      .map((group) => group.filter(Boolean).join('\n'))
      .filter(Boolean)
      .join('\n\n')
  }

  /** The dialects whose elements this one hands to a function of the author's. */
  #others() {
    const found = new Set()
    JSON.stringify(this.#api, (k, v) => {
      if (k === 'element' && v?.dialect) found.add(v.dialect)
      return v
    })
    return [...found].sort()
  }

  /** The dialect's own values, and those of others it takes, which its runtime declares. */
  #values() {
    const found = new Set()
    JSON.stringify(this.#api, (k, v) => {
      if (k === 'value' && v?.name && !KERNELS.has(v.name)) found.add(v.name)
      return v
    })
    return [...found].map(named).sort()
  }

  /** The names of a plan that Python spells otherwise, for what the engine says of one: a whole Python file. */
  spelling = () =>
    new Map([...this.#names].filter(([name, own]) => own !== name && !own.endsWith('_')))

  spellingFile(from) {
    const names = [...this.spelling()].sort(([a], [b]) => (a < b ? -1 : 1))
    return `# Generated by scripts/api/emit-python.mjs from ${from}: do not edit (ADR-027 clause 2).
"""How Python spells each name of ${this.#api.dialect}'s that a plan, and what the engine says of one, spells otherwise."""

SPELLING: dict[str, str] = {
${names.map(([name, own]) => `    ${quoted(name)}: ${quoted(own)},\n`).join('')}}
`
  }
}

/** Why a function of eess-ts's project is judged by none of Python's, and what its author does. */
const OF_A_PROJECT =
  "it binds a project of eess-ts's, which no rule file in Python names: keep it in a rule file in TypeScript"
/** The elements eess-md's engine sends as far as they are known where it could not read one whole (`$unread`). */
const UNREAD = new Set(['MdLink', 'MdMention'])
/** What an author reads of an element's fields until its class has them (plan 0686, task 83). */
const UNTYPED_FIELDS =
  'Its fields are not typed yet: annotate the parameter that is given one as `Any` to read them.'
/** Python's own words, and the names of the terminals, which `eess.internal` writes by hand. */
const PYTHON = [
  ...['Any', 'False', 'None', 'True', 'bool', 'dict', 'int', 'list', 'str', 'tuple'],
  ...['check', 'warn', 'violations'],
]
/** Every name a description laid out for Python gives an author. */
function namesOf(api, snake) {
  const names = [...api.classes, ...api.dicts, ...api.unions].map((c) => c.name)
  const callables = [...api.functions, ...api.classes.flatMap((c) => c.methods)]
  for (const c of callables)
    names.push(
      snake(c.name),
      ...[...c.params, ...(c.options?.fields ?? [])].map((p) => snake(p.name)),
    )
  for (const d of [...api.dicts, ...(api.elements ?? [])])
    names.push(...d.fields.map((f) => snake(f.name)))
  JSON.stringify(api, (k, v) => {
    if (k === 'oneOf') names.push(...v.map(wordOf))
    if ((k === 'element' || k === 'value') && v?.name) names.push(named(v.name))
    return v
  })
  return names
}
const onOneLine = (doc) => doc?.replaceAll('\n\n', ' ')
/** What a generated builder takes of the runtime's values. */
const RUNTIME = [
  'FLAG',
  'MadeFunction',
  'NUMBER',
  'OneOf',
  'Shape',
  'TEXT',
  'Takes',
  'referred',
  'there',
]
/** The plain values of a description, as the runtime holds an argument to one. */
const PLAIN = { text: '_TEXT', number: '_NUMBER', flag: '_FLAG' }
const KERNELS = new Set(['ArchViolation', 'Condition', 'Predicate', 'SilentExclusion'])
const valueName = (t) => (t.is === 'pattern' ? 'Pattern' : named(t.value.name))
