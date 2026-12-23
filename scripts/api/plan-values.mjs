/**
 * Whether a recorded plan is one its description lets an author write (plan 0686, tasks 77 and 78): each
 * step a method of the builder the step before it returned, each argument a value of its parameter's
 * words. It reads descriptions and plans alone, so it says of the vocabulary what the extractor, which
 * wrote it, cannot say of itself; the case replay of task 79 stands on the same walk.
 */
import { RECORDED_INSIDE } from './extract.mjs'

/** The descriptions, asked by name. */
export class Descriptions {
  /**
   * `apis`: each dialect's description, by the dialect's name. `byHand` is filled with the types a value
   * was written out for, where a function of eess's makes one.
   */
  constructor(apis) {
    this.apis = apis
    this.byHand = new Set()
  }

  classOf(dialect, { name, dialect: from }) {
    const at = from ?? dialect
    const found = this.apis.get(at)?.classes.find((c) => c.name === name)
    return found && { dialect: at, class: found }
  }

  /** A builder's method, its own or a base's, with the dialect and the class that describe it. */
  methodOf(builder, name) {
    for (let at = builder; at; ) {
      const method = at.class.methods.find((m) => m.name === name)
      if (method) return { dialect: at.dialect, owner: at.class.name, method }
      const [base] = at.class.extends ?? []
      at = base && this.classOf(at.dialect, base)
    }
    return undefined
  }

  /** The functions a step made by name `name` can be, each with its dialect: by its plan's name. */
  functionsNamed(name) {
    return [...this.apis].flatMap(([dialect, api]) =>
      api.functions
        .filter((f) => f.name === name || f.plan?.name === name)
        .map((f) => ({ dialect, function: f })),
    )
  }

  /**
   * The function a chain begins with, with its dialect: the one its `from` names, or, where a case's own
   * recorder wrote the module it was defined in (`mermaid:core/diagram`), the one of its name, its package's own
   * before another's.
   */
  functionOf({ name, from }) {
    const found = this.functionsNamed(name)
    const at = (is) =>
      found.find(({ dialect, function: f }) => is(f, this.apis.get(dialect).package))
    const own = (p) => [`${p}/`, `${p.replace('@nielspeter/eess-', '')}:`]
    return (
      at((f) => f.plan?.from === from) ??
      at((_, p) => own(p).some((it) => from?.startsWith(it))) ??
      found[0]
    )
  }

  /** Why no signature of a callable takes `args`, or nothing: one does. */
  refuses(dialect, callable, args) {
    const signatures = callable.overloads ?? [callable]
    const why = signatures.map((s) => this.signatureRefuses(dialect, s, args))
    return why.includes(undefined) ? undefined : why[0]
  }

  signatureRefuses(dialect, { params }, args) {
    for (const [i, param] of params.entries()) {
      const given = param.rest ? args.slice(i) : args.slice(i, i + 1)
      if (given.length === 0 && !param.optional && !param.rest) return `${param.name} is not given`
      for (const value of given) {
        // `null`: an argument JavaScript was given as `undefined`, which TypeScript's host writes so.
        if (value === null && param.optional) continue
        const why = this.valueRefuses(dialect, param.type, value)
        if (why) return `${param.name}: ${why}`
      }
      if (param.rest) return undefined
    }
    return args.length > params.length
      ? `${String(args.length)} arguments, of ${String(params.length)}`
      : undefined
  }

  /** Why `value` is not one of a type's, or nothing: it is. */
  valueRefuses(dialect, type, value) {
    if (isInstance(value)) return undefined
    const words = Object.keys(type).filter((k) => WORDS[k])
    if (words.length === 0) return 'its type has no word'
    const why = words.map((k) => WORDS[k](this, dialect, type[k], value, type))
    return why.includes(undefined) ? undefined : why.join(', nor ')
  }

  fieldsRefuse(dialect, fields, value) {
    const named = typeof fields === 'string' ? this.shapeOf(dialect, fields) : fields
    if (!named) return `no option shape ${fields}`
    // What the recorder writes of an object that holds a caller's function: its data, and the members' names.
    const data = value.opaque === undefined ? value : (value.data ?? {})
    const functions = value.members ?? []
    for (const key of [...Object.keys(data ?? {}), ...functions])
      if (!named.some((f) => f.name === key)) return `an option ${key}, which it does not have`
    for (const f of named) {
      // Beside `opaque`, where the recorder read the member by itself (a condition's `description`).
      if (value.opaque !== undefined && value[f.name] !== undefined) continue
      if (functions.includes(f.name)) {
        if (!holdsFunction(f.type)) return `${f.name}: a function, where it takes none`
        continue
      }
      const given = data?.[f.name]
      if (given === undefined || given === null) {
        if (!f.optional) return `${f.name} is not given`
        continue
      }
      const why = this.valueRefuses(dialect, f.type, given)
      if (why) return `${f.name}: ${why}`
    }
    return undefined
  }

  shapeOf(dialect, name) {
    return this.apis.get(dialect).options.find((o) => o.name === name)?.fields
  }

  /** What a chain's last call is, from the function `f` it begins with, or nothing where a step is none of its builder's. */
  endOf(dialect, f, steps) {
    let at = builderAfter(this, dialect, f)
    let last = f
    for (const s of steps) {
      last = this.methodOf(at, s.name)?.method
      at = (last && builderAfter(this, at.dialect, last)) ?? at
    }
    return last
  }

  /**
   * Each step of a chain that is described, with its callable and that one's name: a function's, or its builder's
   * and its own (`LinkRuleBuilder.resolve`).
   */
  *calls([head, ...steps]) {
    const start = this.functionOf(head)
    if (!start) return
    const { dialect, function: f } = start
    yield { step: head, dialect, name: f.name, callable: f }
    let at = builderAfter(this, dialect, f)
    for (const step of steps) {
      const member = f.members?.find((m) => m.name === step.name)
      const own = member
        ? { dialect, owner: f.name, method: member }
        : at && this.methodOf(at, step.name)
      if (!own) return
      const { owner, method } = own
      yield { step, dialect: own.dialect, name: `${owner}.${method.name}`, callable: method }
      at = builderAfter(this, own.dialect, method) ?? at
    }
  }

  /** Everything of a dialect a rule is written with, named as `calls` names it: what asks or judges aside. */
  *callables(dialect) {
    const { functions, classes } = this.apis.get(dialect)
    const writes = ({ role }) => role !== 'query' && role !== 'terminal'
    for (const f of functions.filter(writes)) {
      yield { name: f.name, callable: f }
      for (const m of (f.members ?? []).filter(writes))
        yield { name: `${f.name}.${m.name}`, callable: m }
    }
    for (const c of classes)
      for (const m of c.methods.filter(writes)) yield { name: `${c.name}.${m.name}`, callable: m }
  }

  /** The fields of the options a type is, or nothing: it is none. */
  optionsIn(dialect, type) {
    const all = [type, ...(type.either ?? [])].flatMap(({ options }) =>
      typeof options === 'string' ? this.shapeOf(dialect, options) : (options ?? []),
    )
    return all.length ? all : undefined
  }

  /**
   * An argument without the options that were given as `undefined` (`null` in a plan), at any depth; nothing for one
   * that was, and for options with none given. A key of a map given so stays: it is the author's own.
   */
  given(dialect, type, value) {
    if (value === null) return undefined
    const item = [type, ...(type.either ?? [])].find((t) => t.list)?.list
    if (Array.isArray(value))
      return item ? value.map((v) => this.given(dialect, item, v) ?? v) : value
    const options = this.optionsIn(dialect, type)
    if (!options || !isObject(value) || value.chain || value.host !== undefined) return value
    const fields = Object.entries(value).flatMap(([k, v]) => {
      const own = options.find((o) => o.name === k)
      const inner = own && v !== null ? (this.given(dialect, own.type, v) ?? v) : v
      return own && v === null ? [] : [[k, inner]]
    })
    return fields.length ? Object.fromEntries(fields) : undefined
  }

  /** The options a callable has, or, of the `args` it was given, those that were given: `resolve({ a: { b } })`'s are `a` and `a.b`. */
  optionsOf(dialect, callable, args) {
    const found = new Set()
    const items = (value) =>
      args ? [value.set ?? value].filter(Array.isArray).flat() : [undefined]
    const read = (type, value, at, inside) => {
      if (args && (value === undefined || value === null)) return
      for (const t of type.either ?? []) read(t, value, at, inside)
      for (const item of type.list ? items(value) : []) read(type.list, item, at, inside)
      const fields =
        typeof type.options === 'string' ? this.shapeOf(dialect, type.options) : type.options
      // A shape that holds itself is read once, and a value written out by hand (a predicate) is no option.
      if (
        !fields ||
        type.value ||
        inside.includes(fields) ||
        (args && (typeof value !== 'object' || value.chain))
      )
        return
      for (const f of fields) {
        const given = args ? value[f.name] : undefined
        if (args && (given === undefined || given === null)) continue
        found.add([...at, f.name].join('.'))
        read(f.type, given, [...at, f.name], [...inside, fields])
      }
    }
    for (const { params } of callable.overloads ?? [callable])
      for (const [i, p] of params.entries())
        for (const given of args ? (p.rest ? args.slice(i) : [args[i]]) : [undefined])
          read(p.type, given, [], [])
    return found
  }

  /**
   * What a chain given as a value was given by, where that is not what it makes: `{ waited }`, a promise it was
   * waited for (`parseCodeBlocks()`), or `{ answered }`, the name of a question, whose answer its plan holds
   * (`select()`). Such a call is answered as the rule is written.
   */
  answeredBy([head, ...steps]) {
    const start = this.functionOf(head)
    const last = start && this.endOf(start.dialect, start.function, steps)
    if ((last?.overloads ?? [last]).some((f) => f?.returns?.promise)) return { waited: true }
    return steps.length > 0 && ['query', 'value'].includes(last?.role)
      ? { answered: last.name }
      : {}
  }

  /** Why `value` is none named `wanted`: a chain whose last step makes no such value, or no chain. */
  valueNamedRefuses(wanted, value) {
    // A corpus is named by the id the host holds it under (`PlanContext.refer`).
    if (wanted === 'Corpus' && typeof value?.corpus === 'string') return undefined
    if (!Array.isArray(value?.chain)) return `no ${wanted}`
    const [head, ...steps] = value.chain
    if (isOutside(head)) return undefined
    const made = this.functionsNamed(head.name)
    if (made.length === 0) return `${head.name}(), which no description has`
    const answers = made.some(({ dialect, function: f }) => {
      const last = this.endOf(dialect, f, steps)
      return last && makes(last, wanted)
    })
    return answers ? undefined : `${head.name}(), which makes no ${wanted}`
  }
}

/** Whether a function's answer is a value named `wanted`. */
const makes = (f, wanted) =>
  (f.overloads ?? [f]).some(({ returns: r }) => (r?.value ?? r?.promise?.value)?.name === wanted)

const holdsFunction = (type) => Boolean(type.function) || (type.either ?? []).some(holdsFunction)

const isFunction = (v) => v?.opaque === 'function' || (v?.host !== undefined && v.host !== null)
/** An object the recorder could not write as data: all a plan says of it is its class (`instance of Map`). */
const isInstance = (v) => /^(?:an )?instance of /.test(v?.opaque ?? '')
/**
 * A step no description holds and none should: of a builder class the recorded test wrote itself, or a
 * function of eess's recorded from its own module (`internal:`), that no entry point exports.
 */
export const isOutside = (head) =>
  head.name.startsWith('new ') ||
  head.name === '(built outside the recorder)' ||
  Boolean(head.from?.startsWith('internal:')) ||
  INSIDE.has(head.name)
const INSIDE = new Set([...RECORDED_INSIDE.keys()].map((k) => k.split(' ')[1]))
const isObject = (v) => typeof v === 'object' && v !== null && !Array.isArray(v)

const IS = {
  number: (v) => typeof v === 'number',
  flag: (v) => typeof v === 'boolean',
  pattern: (v) => typeof v?.regex === 'string',
  anything: () => true,
  nothing: (v) => v === null || v === undefined,
  rule: (v) => Array.isArray(v?.chain),
}
const isText = (v) => typeof v === 'string'

/** Each word: why a value is not of it, or nothing. */
const WORDS = {
  is: (d, dialect, word, v) => ((IS[word] ?? isText)(v) ? undefined : `no ${word}`),
  oneOf: (d, dialect, texts, v) => (texts.includes(v) ? undefined : `none of ${texts.join(', ')}`),
  either: (d, dialect, types, v) => {
    const why = types.map((t) => d.valueRefuses(dialect, t, v))
    return why.includes(undefined) ? undefined : why.join(', nor ')
  },
  list: (d, dialect, type, v, { written }) => {
    const items = written === 'set' ? v?.set : v
    if (!Array.isArray(items)) return 'no list'
    return items.map((x) => d.valueRefuses(dialect, type, x)).find(Boolean)
  },
  map: (d, dialect, { values, keys }, v, { written }) => {
    if (written === 'map' ? !Array.isArray(v?.map) : !isObject(v)) return 'no map'
    const entries = written === 'map' ? v.map : Object.entries(v)
    const other = keys && entries.find(([k]) => !keys.includes(k))
    if (other) return `a key ${other[0]}, which it does not have`
    return entries.map(([, x]) => d.valueRefuses(dialect, values, x)).find(Boolean)
  },
  function: (d, dialect, _, v) => (isFunction(v) ? undefined : 'no function'),
  options: (d, dialect, fields, v, { value }) => {
    if (!isObject(v) || v.chain || v.opaque === 'function') return 'no options'
    const why = d.fieldsRefuse(dialect, fields, v)
    if (value && !why) d.byHand.add(value.name)
    return why
  },
  value: (d, dialect, { name }, v) => d.valueNamedRefuses(name, v),
  class: (d, dialect, _, v) => (Array.isArray(v?.chain) ? undefined : 'no builder'),
  element: () => 'an element, which only the engine hands on',
  typeParam: () => undefined,
  untyped: () => undefined,
}

/**
 * Every step of a chain its description does not let an author write, `{ step, why }`: walked from the
 * function that starts it, each step's builder the one before it returned, each in a role that stands
 * there. `inside`: the chain is an argument of another; the whole of what was asked, it may be a query's
 * call, and may end in the terminal that ran it.
 */
export function unwritten(descriptions, chain, inside = false) {
  const [head, ...rest] = chain
  const starts = descriptions.functionsNamed(head.name)
  if (starts.length === 0) return [{ step: head.name, why: 'no description has it' }]
  const answers = starts.map(({ dialect, function: f }) => {
    const why = head.args ? descriptions.refuses(dialect, f, head.args) : undefined
    const out = why ? [{ step: `${head.name}()`, why }] : []
    if (inside && !isGiven(f))
      out.push({ step: `${head.name}()`, why: `a ${f.role}, given as a value` })
    let at = builderAfter(descriptions, dialect, f)
    for (const [i, s] of rest.entries()) {
      const member = f.members?.find((m) => m.name === s.name)
      const own = member ? { dialect, method: member } : at && descriptions.methodOf(at, s.name)
      if (!own)
        return [
          ...out,
          {
            step: `${head.name}()….${s.name}()`,
            why: `no step of ${at?.class.name ?? 'what it makes'}`,
          },
        ]
      if (i === 0 && f.role !== 'entry')
        out.push({ step: `${head.name}()`, why: `a ${f.role}, which starts no rule` })
      const step = `${at?.class.name ?? head.name}.${s.name}()`
      const refused = descriptions.refuses(own.dialect, own.method, s.args ?? [])
      if (refused) out.push({ step, why: refused })
      if (!stands(own.method.role, i === rest.length - 1, inside))
        out.push({ step, why: `a ${own.method.role}, where a step stands` })
      at = builderAfter(descriptions, own.dialect, own.method) ?? at
    }
    return out
  })
  // Two dialects have a function of this name (`classes()`): the one that fits the chain best is its own.
  return answers.sort((a, b) => a.length - b.length || depth(b) - depth(a))[0]
}

/** Whether a function's call may be an argument: a value, a rule, or what the engine judged and answers as one. */
const isGiven = (f) =>
  f.role === 'value' || f.role === 'entry' || (f.role === 'judge' && Boolean(f.returns?.value))

/** Whether a method of a role stands where it does: a step anywhere, a value or a terminal at the end. */
const stands = (role, last, inside) =>
  role === 'step' || (last && (role === 'value' || (role === 'terminal' && !inside)))

/** How far a chain was walked before a step was found to be no step. */
const depth = (answer) => (answer.some((a) => a.why.startsWith('no step')) ? 0 : 1)

/** The builder a callable returns, where it returns one: `undefined` for its own (`self`) or none. */
function builderAfter(descriptions, dialect, callable) {
  const { returns } = callable.overloads?.[0] ?? callable
  return returns?.class && descriptions.classOf(dialect, returns.class)
}
