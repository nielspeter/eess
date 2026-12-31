/**
 * How a dialect whose builders are TypeScript's reads in Python (ADR-027 clause 2; plan 0686, task 82): its
 * description, in the form eess-py's is written in by hand, so that one emitter writes both. The steps, their
 * arguments and their words are the description's; what differs is what a Python author would write.
 *
 * - **Stages.** One TypeScript class offers every step at every place, and says which wait for `that()` or `should()`
 *   by its phase. Python has a class for each place, as eess-py's (`Docs`, `DocsFilters`, `DocsConditions`,
 *   `DocsRule`), so that a type checker says what may follow, and only a rule has terminals. A class is named after the
 *   function that starts it, a step is put where its kind says, and one that is both a filter and a condition stands in
 *   each place.
 * - **Options.** The options of a call are its keyword-only parameters; a parameter before them is given by its place
 *   alone, so its name is no promise; but `because(reason=…)`, which eess-py's authors write.
 * - **Its words.** A type that TypeScript declares as one interface, made by a function or written out by hand
 *   (`AnchorRule`), is two in Python: the value, and the dict (`AnchorRuleDict`). A predicate or a condition is
 *   written with the kernel's `define_predicate()` and `define_condition()` alone.
 *
 * What of a description Python does not offer is `LEFT_OUT` and `NO_PARAMETER`, each with why, and where the why is a
 * decision (plan 0686, task 115) it says so. Nothing is left out in
 * silence: what is in neither place stops the emitter, and so does an entry there that names nothing (`staleIn`).
 */

/** What Python does not offer of a description, by its name or its role, with why. */
export const LEFT_OUT = new Map([
  [
    'query',
    "a question about a corpus or a finding, which no rule is written with. Decided to stay out: what a rule found is its receipt's to say, and what a corpus holds is asked of a rule's function, which is handed each element as a record",
  ],
  ['terminal', "the runtime's, written by hand (`eess.internal.Terminals`)"],
  [
    'eess-ts',
    "a binding of eess-ts's project, whose builders are not written in Python (plan 0686, out of scope): written here by its name, to refuse",
  ],
  [
    'judge',
    'what a binding counts, or reads of one line: a question, as those of `query`, for a receipt says what was examined',
  ],
  [
    'files',
    "a selection of files for `correspondence()`, written by hand (`eess_crossvalidate._files`, plan 1075): it is no rule and no value a plan writes, for it reads the disk as it is called and hands back a dict of its author's own label and function",
  ],
  [
    'TerminalBuilder.severity',
    'a terminal of a given severity: `check()` and `warn()` are the two',
  ],
  ['collectResult', "a receipt made by hand, which a rule's `violations()` returns"],
  ['mergeCollectResults', 'as `collectResult()`'],
  [
    'dispatchRule',
    'what a preset is written with. Decided to stay out: a preset in Python is a function that returns its rules for `RULES`, each judged and reported by the one run, so nothing dispatches or reports by hand',
  ],
  ['finishPreset', 'as `dispatchRule()`'],
  ['reportViolations', 'as `dispatchRule()`'],
  [
    'diffAware',
    "an option of the terminals, which come with the kernel's `terminal` (plan 0686, task 99)",
  ],
  [
    'withBaseline',
    "as `diffAware()`: a baseline is the command line's, `eess baseline` and `eess check --baseline` (plan 1063)",
  ],
  [
    'globAnyOf',
    "the globs a predicate written by hand declares. Decided to stay out: a function of the author's reads a record and names no glob, so it has none that could match nothing; a glob is given to a filter of eess's own, which says so",
  ],
  ['globNode', 'as `globAnyOf()`'],
])

/** The parameters and the keys of an option Python does not take, each with why. */
const NO_PARAMETER = new Map([
  ['globs', LEFT_OUT.get('globAnyOf')],
  ['declarationSpelling', 'how a TypeScript preset spells its declaration'],
  ['signal', "`AbortSignal`, JavaScript's own, which a parser is told to stop by"],
])
/** The entries of the two that nothing is left out by, of what `layOut` says of each description. */
export const staleIn = (leftOut) => {
  const by = new Set([...leftOut].flatMap((each) => [...each.values()]))
  return [...LEFT_OUT.keys(), ...NO_PARAMETER.keys()].filter((entry) => !by.has(entry))
}
/** The values an author writes by a function of eess's alone, whatever TypeScript's interface lets be written by hand. */
const BY_FUNCTION = new Set(['Predicate', 'Condition', 'ArchViolation'])
/** Those an author may write by hand, as a dict: a rule's `select()` makes one, and a list of the author's own is one too. */
const BY_HAND = new Set(['Selection'])

/**
 * An argument given by its place whose name says nothing to an author, as Python calls it: what is wrong with one is
 * told by it.
 */
const NAMED_FOR = new Map([
  ['re', 'pattern'],
  ['p', 'predicate'],
  ['input', 'predicate'],
  ['set', 'features'],
  // eess-mermaid's, whose `project` is a diagram.
  ['diagram.input', 'path_or_text'],
  ['classes.project', 'diagram'],
])

/**
 * The parameters a type asks for and a call runs without, in Python as in TypeScript, where what a call leaves out is
 * `undefined` and the engine tells its author of it. `silent()` took no reason until 2.0: a call without one, were it refused,
 * would stop every rule of its file, and its author would never see whether the entry waives anything (bug 1124).
 */
const ASKED_BY_TYPE = new Set(['silent.reason'])

/**
 * The options whose list or dict names what is asked for, so that an empty one asks for less than its author wrote: a list
 * that was computed and came out empty. `columns`: any table has all of no columns.
 */
const FILLED = new Set(['columns'])

/** The functions of a list of arguments that refuse none: Python's signature asks for the first by itself. */
const AT_LEAST_ONE = new Set(['and', 'or'])

/**
 * The builders whose elements no engine selects for a correspondence, each with why: `select()` is not written on them, for a
 * step that always refuses is no step.
 */
const NOT_SELECTED = new Map([
  [
    'CodeBlockRuleBuilder',
    "its elements are a parser's verdicts of the blocks, made as the rule is written, and eess-md's engine selects none (`SELECTED_NATIVELY`, `packages/md/src/native-collect.ts`)",
  ],
])

const capital = (s) => s[0].toUpperCase() + s.slice(1)

/** A description and the kernel's as Python's builder of it is written: `{ api, leftOut }`, each name left out to its entry. */
export function layOut(api, kernel) {
  const layout = new Layout(api, kernel)
  return { api: layout.api(), leftOut: layout.leftOut }
}

/**
 * What a function is to an author. One that judges as it is called and hands the findings back is a preset, whichever dialect
 * has it; one of a project no Python author has is left out by that dialect's name, and refuses by its own.
 */
const standsAs = ({ role, params, returns }) => {
  if (role !== 'judge') return role
  if (params.some((p) => p.type.value?.dialect === 'eess-ts')) return 'eess-ts'
  return returns.value?.name === 'CollectResult' ? 'preset' : role
}

class Layout {
  #own
  #kernel
  #isKernel
  /** The named dicts of options and the dicts within them, by their name in Python, each once. */
  #dicts = new Map()
  /** The unions of dicts that have a name, by it. */
  #unions = new Map()
  leftOut = new Map()

  constructor(own, kernel) {
    this.#own = own
    this.#kernel = kernel
    this.#isKernel = own.dialect === kernel.dialect
  }

  api() {
    const { dialect, package: from } = this.#own
    const functions = this.#own.functions.map((f) => ({ ...f, role: standsAs(f) }))
    const offered = functions.filter((f) => !this.#left(f.name, f.role))
    const refused = functions.filter((f) => f.role === 'eess-ts')
    // The functions first: a dict two of them share is named after the first.
    const laid = offered.map((f) => this.#function(f))
    const classes = this.#isKernel
      ? [this.#rule(), ...offered.flatMap((f) => this.#correspondence(f))]
      : offered.flatMap((f) => this.#stages(f))
    // What a function of the author's is given, where the description says its fields (`elementClasses`).
    const elements = this.#own.elements?.map((e) => ({
      ...e,
      // A field that only another host's runtime makes is none of Python's record.
      fields: e.fields
        .filter((f) => !f.host || f.host === 'python')
        .map((f) => ({ ...f, type: this.#type(f.type, e.name + capital(f.name)) })),
    }))
    const [dicts, unions] = [[...this.#dicts.values()], [...this.#unions.values()]]
    return { dialect, package: from, classes, functions: laid, refused, dicts, unions, elements }
  }

  /** Whether Python leaves a thing out, by its name or by what it is; noted. */
  #left(name, role) {
    const entry = [name, role].find((one) => LEFT_OUT.has(one))
    if (entry) this.leftOut.set(name, entry)
    return entry !== undefined
  }

  /** Whether Python does not take a parameter or a key of `at`'s; noted. One of a type only JavaScript has is named there. */
  #notTaken(at, { name, type }) {
    if (NO_PARAMETER.has(name)) this.leftOut.set(`${at} ${name}`, name)
    else if (type.untyped)
      throw new Error(
        `python-layout: ${at} has ${name}, of a type of JavaScript's, and NO_PARAMETER does not name it`,
      )
    return NO_PARAMETER.has(name)
  }

  // ─── The classes ──────────────────────────────────────────────────────────────────────────────────────────

  /** The kernel's class of every rule: the steps after a condition that every dialect has. */
  #rule() {
    const { methods } = this.#kernel.classes.find((c) => c.name === 'TerminalBuilder')
    const steps = methods.filter((m) => m.role === 'step')
    for (const m of methods) if (m.role !== 'step') this.#left(`TerminalBuilder.${m.name}`, m.role)
    return {
      name: 'Rule',
      runtime: 'Terminals',
      at: 'Rule',
      methods: steps.map((m) => ({
        ...this.#step(m, 'TerminalBuilder', { self: true }),
        named: true,
      })),
    }
  }

  /**
   * The classes of the kernel's own rule, `correspondence()`: it selects nothing, for its two sides are given, so it has
   * its checks and no filters, and a check may follow the call itself as it may follow `should()`.
   */
  #correspondence(entry) {
    if (entry.role !== 'entry') return []
    const c = this.#classOf(entry.returns.class)
    const steps = this.#steps(c)
    const name = capital(entry.name)
    const at = { conditions: `${name}Conditions`, rule: `${name}Rule` }
    // Each class is of the two sides' elements, as TypeScript's builder is: a step's functions are typed by them.
    const generics = c.typeParams.map((p) => p.name)
    const to = (stage) => ({ class: { name: at[stage], generics } })
    const phase = (step) => steps.all.filter(({ m, owner }) => m.name === step && owner === c.name)
    const placed = (found, returns) => found.map(({ m, owner }) => this.#step(m, owner, returns))
    const says = (place) => `${place} of \`${entry.name}\`.`
    return [
      {
        name: at.conditions,
        generics,
        at: at.conditions,
        doc: says('The checks'),
        methods: placed(
          steps.all.filter(({ m }) => m.kind === 'condition'),
          to('rule'),
        ),
      },
      {
        name,
        generics,
        at: name,
        doc: says('The rules'),
        extends: [{ name: at.conditions, generics }],
        methods: placed(phase('should'), to('conditions')),
      },
      {
        name: at.rule,
        generics,
        at: at.rule,
        doc: says('A rule'),
        extends: [{ name: 'Rule' }],
        methods: placed(phase('andShould'), to('conditions')),
      },
    ]
  }

  /** The classes of the rules a function starts, one for each place a step stands. */
  #stages(entry) {
    if (entry.role !== 'entry') return []
    const c = this.#classOf(entry.returns.class)
    if (this.#names.get(c.name) !== entry.name) return []
    const steps = this.#steps(c)
    const name = capital(entry.name)
    const element = steps.element
    const at = { filters: `${name}Filters`, conditions: `${name}Conditions`, rule: `${name}Rule` }
    const to = (stage) => ({ class: { name: at[stage] } })
    const of = (kinds) => steps.all.filter(({ m }) => kinds.includes(m.kind))
    const phase = (step) => steps.all.find(({ m }) => m.name === step)
    const placed = (found, returns, brand) =>
      found.map(({ m, owner }) => this.#step(m, owner, returns, { brand, element }))
    const says = (place) => `${place} of \`${entry.name}\`.`
    return [
      // Before what stands on them, as Python reads a class's bases.
      {
        name: at.filters,
        at: at.filters,
        doc: says('The filters'),
        methods: [
          ...placed(of(['filter', 'dual']), { self: true }, 'Predicate'),
          ...placed([phase('and')], { self: true }),
          ...placed([phase('should')], to('conditions')),
          ...this.#select(c, element),
        ],
      },
      {
        name,
        at: name,
        doc: says('The rules'),
        extends: [{ name: at.filters }],
        methods: placed([phase('that')], to('filters')),
      },
      {
        name: at.conditions,
        at: at.conditions,
        doc: says('The conditions'),
        methods: [
          ...placed(of(['condition', 'dual']), to('rule'), 'Condition'),
          ...placed(
            of(['declaration']).filter(({ m }) => m.name !== 'expectAllExcluded'),
            to('rule'),
          ),
        ],
      },
      {
        name: at.rule,
        at: at.rule,
        doc: says('A rule'),
        extends: [{ name: 'Rule', dialect: 'kernel' }],
        methods: placed([phase('andShould')], to('conditions')),
      },
    ]
  }

  /**
   * `select()`, the kernel's: what the rule's filters admit, as one side of a `correspondence()`. It stands with the filters, for
   * it reads no condition, and its function is handed the builder's own element.
   */
  #select(c, element) {
    const select = this.#kernel.classes
      .find((k) => k.name === 'RuleBuilder')
      .methods.find((m) => m.name === 'select')
    if (!select || !element || NOT_SELECTED.has(c.name)) return []
    // The kernel's builder is of any element; this one's is its own.
    const params = JSON.parse(
      JSON.stringify(select.params).replaceAll(
        /"typeParam":"T"/g,
        `"element":${JSON.stringify({ name: element })}`,
      ),
    )
    return [
      {
        ...this.#callable(select.name, 'RuleBuilder.select', select.doc, params),
        returns: { selection: { element: { name: element } } },
      },
    ]
  }

  /**
   * The function each builder's classes are named after: of two that start one (`terms` and `fields`), the one whose name
   * the class has.
   */
  get #names() {
    const names = new Map()
    for (const f of this.#own.functions)
      if (f.role === 'entry' && f.returns.class && !LEFT_OUT.has(f.name)) {
        const { name } = this.#classOf(f.returns.class)
        const stem = name.replace(/RuleBuilder$/, '').toLowerCase()
        if (!names.has(name) || f.name.toLowerCase().startsWith(stem)) names.set(name, f.name)
      }
    return names
  }

  #classOf({ name, dialect }) {
    const from = dialect === this.#kernel.dialect ? this.#kernel : this.#own
    const found = from.classes.find((c) => c.name === name)
    if (!found) throw new Error(`python-layout: ${from.dialect} has no class ${name}`)
    return found
  }

  /** Every step a builder has, its own before its bases', and the element it judges. */
  #steps(c) {
    const all = []
    let element
    for (let at = c; at; ) {
      for (const m of at.methods)
        if (m.role === 'step') all.push({ m, owner: at.name })
        // Placed among the filters, by `#select`.
        else if (`${at.name}.${m.name}` === 'RuleBuilder.select') continue
        else if (!this.#left(`${at.name}.${m.name}`, m.role))
          throw new Error(`python-layout: ${at.name}.${m.name} is a ${m.role} and has no place`)
      const [base] = at.extends ?? []
      element ??= base?.typeArgs?.[0]?.element?.name
      // A base is the class's own dialect's, where it names none.
      const { dialect } = this.#kernel.classes.includes(at) ? this.#kernel : this.#own
      at = base && this.#classOf({ dialect, ...base })
    }
    for (const { m, owner } of all)
      if (!KINDS.has(m.kind))
        throw new Error(`python-layout: ${owner}.${m.name} has no kind, so no place in Python`)
    return { all, element }
  }

  #step(m, owner, returns, { brand, element } = {}) {
    // `satisfy(custom)`: a predicate among the filters and a condition among the conditions, of this builder's element.
    const branded = (type) => {
      const own = type.either?.find((t) => t.value?.name === brand)
      return own ? { value: { name: brand, typeArgs: [{ element: { name: element } }] } } : type
    }
    const params = m.params.map((p) =>
      brand && m.name === 'satisfy'
        ? { ...p, name: brand.toLowerCase(), type: branded(p.type) }
        : p,
    )
    const at = `${owner}.${m.name}${brand && m.name === 'satisfy' ? ` (${brand})` : ''}`
    const { asked, typeParams } = m
    return { ...this.#callable(m.name, at, m.doc, params), asked, typeParams, returns }
  }

  // ─── The functions ────────────────────────────────────────────────────────────────────────────────────────

  #function(f) {
    // Of a function with several signatures, the one a rule is written with: `and()` of matchers has none in Python.
    const { params: all, returns, typeParams, doc } = f.overloads?.[0] ?? f
    const [first, ...more] = all
    const params = AT_LEAST_ONE.has(f.name)
      ? [{ name: 'first', type: first.type }, first, ...more]
      : all
    return {
      ...this.#callable(f.name, f.name, f.doc ?? doc, params),
      role: f.role,
      asked: f.asked,
      entryPoint: f.entryPoints[0],
      plan: f.plan,
      typeParams,
      returns:
        f.role === 'entry'
          ? {
              class: {
                name: capital(this.#names.get(returns.class.name)),
                // The kernel's own rule is of its two sides' elements; a dialect's classes are of none.
                ...(this.#isKernel
                  ? { generics: returns.class.typeArgs?.map((a) => a.typeParam) }
                  : {}),
              },
            }
          : (returns.promise ?? returns),
    }
  }

  // ─── The parameters ───────────────────────────────────────────────────────────────────────────────────────

  /** A callable's name, doc and parameters: those before the options by their place, and the options each by its name. */
  #callable(name, at, doc, params) {
    const own = params.filter((p) => !this.#notTaken(at, p))
    const placed = own.filter((p) => !this.#fields(p.type))
    const options = own.filter((p) => this.#fields(p.type))
    if (options.length > 1 || (options.length && own.at(-1) !== options[0]))
      throw new Error(`python-layout: ${at} takes options before another argument`)
    const [last] = options
    const fields =
      last &&
      this.#taken(
        this.#fields(last.type),
        typeof last.type.options === 'string'
          ? { name: stem(last.type.options), of: last.type.options }
          : { name: capital(name), of: at },
      )
    return {
      name,
      at,
      doc,
      params: placed.map(({ name: p, type, rest, optional }) => ({
        name: NAMED_FOR.get(`${name}.${p}`) ?? NAMED_FOR.get(p) ?? p,
        type: this.#type(type, capital(name) + capital(p)),
        rest,
        optional,
        askedByType: ASKED_BY_TYPE.has(`${name}.${p}`),
      })),
      options: fields && { of: last.type.options, fields, optional: last.optional ?? false },
    }
  }

  /** The fields of a type that is options and no value of eess's own, or nothing: it is none. */
  #fields(type) {
    if (type.value || !type.options) return undefined
    return typeof type.options === 'string' ? this.#shape(type.options).fields : type.options
  }

  #shape = (name) =>
    this.#own.options.find((o) => o.name === name) ??
    this.#kernel.options.find((o) => o.name === name)

  #taken = (fields, owner) =>
    fields
      .filter((f) => !this.#notTaken(owner.of, f))
      .map((f) => ({
        name: f.name,
        at: `${owner.of}.${f.name}`,
        doc: f.doc,
        optional: f.optional ?? false,
        filled: FILLED.has(f.name),
        type: this.#type(f.type, owner.name + capital(f.name)),
      }))

  /** A type with each dict in it named, as Python has no type for one that is not; `at` names one that has no name. */
  #type(type, at) {
    if (type.either && type.name) return this.#union(type)
    if (type.either) return { either: type.either.map((t) => this.#type(t, at)) }
    if (type.list) return { list: this.#type(type.list, at) }
    if (type.map) return { map: { ...type.map, values: this.#type(type.map.values, at) } }
    if (type.function) {
      const { params, returns } = type.function
      return {
        function: {
          params: params.map((p) => ({ ...p, type: this.#type(p.type, at + capital(p.name)) })),
          // A function of the author's answers when it returns: Python's rules wait for no promise.
          returns: this.#type(answered(returns), at),
        },
      }
    }
    if (type.value && (BY_FUNCTION.has(type.value.name) || !type.options))
      return {
        value: { ...type.value, typeArgs: type.value.typeArgs?.map((t) => this.#type(t, at)) },
      }
    // What is made by a function, or written by hand as its interface says: the value, or the dict.
    if (type.value && BY_HAND.has(type.value.name))
      return this.#dict(type.options, type.value.typeArgs, `${type.value.name}Dict`)
    if (type.value)
      return {
        either: [
          { value: type.value },
          this.#dict(type.options, type.value.typeArgs, `${type.value.name}Dict`),
        ],
      }
    if (type.options)
      return this.#dict(
        type.options,
        type.typeArgs,
        typeof type.options === 'string' ? stem(type.options) : at,
      )
    return type
  }

  /**
   * A union of shapes that has a name: its dicts are named after it and the one word that tells each from the others
   * (`{ outcome: 'valid' }` of `CodeBlockVerdict`: `CodeBlockVerdictValid`).
   */
  #union({ name, either }) {
    const dicts = either.map((t) => {
      const [word] = t.options.flatMap((f) => (f.type.oneOf?.length === 1 ? f.type.oneOf : []))
      if (!word) throw new Error(`python-layout: a shape of ${name} has no word that tells it`)
      return this.#dict(t.options, undefined, name + capital(word))
    })
    this.#unions.set(name, { name, at: name, dicts: dicts.map((d) => d.dict.name) })
    return { union: { name }, either: dicts }
  }

  /** The dict of a shape, by its name; one of equal fields that has another name already is that one. */
  #dict(options, typeArgs, name) {
    const shape = typeof options === 'string' ? this.#shape(options) : { fields: options }
    if (!shape) throw new Error(`python-layout: no shape ${options}`)
    const known = [...this.#dicts.values()].find(
      (d) => d.of === options || (Array.isArray(options) && said(d.from) === said(options)),
    )
    if (known) return { dict: { name: known.name, typeArgs: typeArgs ?? params(known) } }
    const at = typeof options === 'string' ? options : name
    const held = {
      name,
      of: options,
      at,
      from: shape.fields,
      doc: shape.doc,
      typeParams: shape.typeParams,
    }
    if (this.#dicts.has(name)) throw new Error(`python-layout: two dicts are named ${name}`)
    this.#dicts.set(name, held)
    held.fields = this.#taken(shape.fields, { name, of: at })
    held.typeParams ??= [...new Set(paramsIn(held.fields))].map((n) => ({ name: n }))
    return { dict: { name, typeArgs: typeArgs ?? params(held) } }
  }
}

const KINDS = new Set([
  'phase',
  'filter',
  'condition',
  'dual',
  'declaration',
  'metadata',
  'exclusion',
])
const answered = ({ either, ...type }) => {
  const now = either?.filter((t) => !t.promise)
  return now ? (now.length > 1 ? { either: now } : now[0]) : type
}
const stem = (name) => name.replace(/Options$/, '')
const params = ({ typeParams }) => typeParams?.map(({ name }) => ({ typeParam: name }))
/** A shape's fields without their docs: two that say the same are one dict. */
const said = (fields) =>
  JSON.stringify(fields, (k, v) => (k === 'doc' || k === 'ts' ? undefined : v))
const paramsIn = (v) =>
  typeof v !== 'object' || v === null
    ? []
    : typeof v.typeParam === 'string'
      ? [v.typeParam]
      : Object.values(v).flatMap(paramsIn)
