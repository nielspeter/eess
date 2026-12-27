/**
 * A TypeScript type in the words of eess's vocabulary (plan 0686, tasks 77 and 78): what a host that is
 * not TypeScript reads of a type, beside TypeScript's own text. The words are the schema's
 * (`native/api/eess-api-1.schema.json`, `type`), and each says how a plan writes a value of it
 * (`native/conformance/eess-plan-1.schema.json`, `plan-value`).
 *
 * The words are derived from the type by the checker, never from a list of eess's types: a value a
 * described function makes (`value`) is a type one of them returns, a rule (`is: "rule"`) one that every
 * builder with a terminal is assignable to, an element (`element`) one the engine hands a caller's
 * function. A type with no word is refused, unless `UNTYPED` names it with why; so is one whose word
 * would say less than the type does (a tuple of two types, a closed set of numbers).
 */
import ts from 'typescript'
import { byText, moduleKey } from './recorders.mjs'

/** The types no word is for, each with why: what a host does with one is said where it is met. */
export const UNTYPED = new Map([
  ['CompilerOptions', "TypeScript's own compiler options, by their names in a tsconfig.json"],
  ['GraphQLSchemaLike', "the `graphql` package's own schema object"],
  [
    'SyntaxKind',
    "ts-morph's own numbering of TypeScript's syntax kinds, another in each of its versions: no other host can give one",
  ],
  [
    'AbortSignal',
    "JavaScript's own way to stop a call that ran over its budget: a host gives its language's",
  ],
])

/**
 * The types a function of eess's makes that an author also writes out, as TypeScript's structural types
 * let them (`{ description, test }` for a `Predicate`): described both ways, `value` and `options`. True
 * where a recorded plan holds one written by hand, which `scripts/api/api.test.mjs` holds this map to,
 * both ways round; false where no plan can, for a caller's function answers with it.
 */
export const WRITTEN_BY_HAND = new Map([
  ['AnchorRule', true],
  ['ArchViolation', false],
  ['Condition', true],
  ['ExpressionMatcher', true],
  ['GlobTree', true],
  ['PairCondition', true],
  ['Predicate', true],
  ['Selection', true],
])

const { TypeFlags, ObjectFlags } = ts

/** The symbol a type is known by: its class's or interface's, or, where it has none, its alias's. */
export function symbolOf(type) {
  const own = type.getSymbol()
  const named = own && own.getName() !== '__type' && own.getName() !== '__object'
  return named ? own : (type.aliasSymbol ?? own)
}
const nameOf = (type) => symbolOf(type)?.getName()
const filesOf = (symbol) => (symbol?.declarations ?? []).map((d) => d.getSourceFile().fileName)

/** Whether a symbol is declared in an eess package. */
const isOurs = (symbol) => filesOf(symbol).some((f) => moduleKey(f))

/** The npm package a symbol comes from, where it is one whose views eess hands on (`ts-morph`, `mdast`). */
function packageOf(symbol) {
  const [file = ''] = filesOf(symbol)
  const [, name] = /.*\/node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(file) ?? []
  return name === 'typescript' || name === '@types/node' ? undefined : name?.replace('@types/', '')
}

/** The words of one package's types. `shape` records a named option shape and answers its name. */
export class Vocabulary {
  /**
   * `checker`; `made`: the symbols of the types a described function returns; `elements`: of those the step classes
   * select; `rules`: the types every rule is an instance of one of; `ref`: a symbol's name, and its
   * dialect where it is another's; `step`: the step class a type is an instance of; `shape` and `param`: an
   * object of data, and a parameter, as the description writes them; `takes`: told each type met, and
   * `handed`: reads what a caller's function is handed, which nothing takes.
   */
  constructor(given) {
    Object.assign(this, given)
  }

  /** The words of `type`, or an error that says which type has none. */
  words(type, node) {
    const step = this.step(type, node)
    if (step) return { class: step }
    if (UNTYPED.has(nameOf(type))) return { untyped: UNTYPED.get(nameOf(type)) }
    if (type.isUnion()) return this.union(type, node)
    if (type.flags & TypeFlags.TypeParameter) return { typeParam: type.getSymbol().getName() }
    const word = primitive(type)
    if (word) return { is: word }
    if (type.isStringLiteral()) return { oneOf: [type.value] }
    if (type.flags & TypeFlags.Number) return { is: 'number' }
    if (type.flags & TypeFlags.NumberLike) throw this.noWord(type, node, 'one of some numbers')
    if (type.flags & TypeFlags.BooleanLike) return { is: 'flag' }
    return this.object(type, node)
  }

  /** A union, `undefined` aside: a flag, one of some texts, or either of several types. */
  union(type, node) {
    const parts = type.types.filter((t) => !(t.flags & TypeFlags.Undefined))
    if (parts.every((t) => t.flags & TypeFlags.BooleanLike)) return { is: 'flag' }
    const texts = parts.filter((t) => t.isStringLiteral()).map((t) => t.value)
    const flags = parts.filter((t) => t.flags & TypeFlags.BooleanLike)
    const others = parts.filter((t) => !t.isStringLiteral() && !flags.includes(t))
    const words = [
      ...(texts.length ? [{ oneOf: texts.sort(byText) }] : []),
      ...others.map((t) => this.words(t, node)),
      ...(flags.length ? [{ is: 'flag' }] : []),
    ]
    if (words.length === 1) return words[0]
    // A union of shapes that have no name of their own has one, by which an author writes a value of it.
    const named = type.aliasSymbol && words.every((w) => Array.isArray(w.options))
    return { either: words, ...(named ? this.ref(type.aliasSymbol) : {}) }
  }

  /** The refusal of a type: `why`, where a word would say less than it does. */
  noWord(type, node, why) {
    const said = this.checker.typeToString(type, node)
    return new Error(`no word of the vocabulary for ${said}${why ? ` (${why})` : ''}`)
  }

  /** The type of each of a list's values: an array's, or a tuple's where they are all of one. */
  each(type, node) {
    const items = this.checker.getTypeArguments(type)
    if (new Set(items).size > 1) throw this.noWord(type, node, 'a list of several types, by place')
    if (items.length === 0) throw this.noWord(type, node, 'a list of nothing')
    return items[0]
  }

  object(type, node) {
    const { checker } = this
    this.takes(type)
    const symbol = symbolOf(type)
    const name = nameOf(type)
    if (name === 'RegExp' && !isOurs(symbol)) return { is: 'pattern' }
    if (checker.isArrayType(type) || checker.isTupleType(type))
      return { list: this.words(this.each(type, node), node) }
    if (name === 'Iterable') return { list: this.words(checker.getTypeArguments(type)[0], node) }
    if (name === 'ReadonlySet' || name === 'Set')
      return { list: this.words(checker.getTypeArguments(type)[0], node), written: 'set' }
    if (name === 'Promise' || name === 'PromiseLike')
      return { promise: this.words(checker.getTypeArguments(type)[0], node) }
    if (name === 'ReadonlyMap' || name === 'Map') {
      const [keys, values] = checker.getTypeArguments(type)
      if (!(keys.flags & TypeFlags.String)) throw this.noWord(type, node, 'a map by no text')
      return { map: { values: this.words(values, node) }, written: 'map' }
    }
    const partial = name === 'Partial' ? type.aliasTypeArguments?.[0] : undefined
    if (partial && UNTYPED.has(nameOf(partial))) return { untyped: UNTYPED.get(nameOf(partial)) }
    if (type.getConstructSignatures().length > 0) throw this.noWord(type, node, 'a constructor')
    const [signature, another] = type.getCallSignatures()
    if (another) throw this.noWord(type, node, 'a function of several signatures')
    const callback = signature && { function: this.callback(signature, node) }
    // A type a function of eess's makes; where it is a function, an author may write one too (`KeyFn`).
    if (symbol && this.made.has(symbol)) {
      const args =
        symbol === type.aliasSymbol
          ? (type.aliasTypeArguments ?? [])
          : checker.getTypeArguments(type)
      const typeArgs = args.map((a) => this.words(a, node))
      const value = { ...this.ref(symbol), ...(typeArgs.length ? { typeArgs } : {}) }
      const byHand = WRITTEN_BY_HAND.has(symbol.getName()) && { options: this.shape(type, node) }
      return { value, ...callback, ...byHand }
    }
    if (callback) return callback
    if (isRecord(type, checker)) return this.record(type, node)
    if (checker.getIndexInfosOfType(type).length > 0)
      throw this.noWord(type, node, 'names of its own beside any other')
    const from = packageOf(symbol)
    if (from) return { element: { name, package: from } }
    if (symbol && this.elements.has(symbol)) return { element: this.ref(symbol) }
    if (
      this.rules.some((t) => checker.isTypeAssignableTo(t, type)) &&
      hasMethod(type, checker, node)
    )
      return { is: 'rule' }
    // A class or an interface of JavaScript's own (`Date`) is no object of data, whatever its members.
    const theirs =
      symbol && symbol.flags & (ts.SymbolFlags.Class | ts.SymbolFlags.Interface) && !isOurs(symbol)
    const shape = theirs ? undefined : this.shape(type, node)
    if (shape) return { options: shape }
    throw this.noWord(type, node)
  }

  /** `Record<string, X>`, or a record of named keys that all hold an X (`Partial<Record<'a' | 'b', X>>`). */
  record(type, node) {
    const { checker } = this
    const index = checker.getIndexTypeOfType(type, ts.IndexKind.String)
    if (index) return { map: { values: this.words(index, node) } }
    const props = checker.getPropertiesOfType(type)
    const values = this.words(checker.getTypeOfSymbolAtLocation(props[0], node), node)
    return { map: { values, keys: props.map((p) => p.getName()).sort(byText) } }
  }

  /** A function the caller writes: what it is given, and what it answers, `nothing` where it may answer none. */
  callback(signature, node) {
    const params = this.handed(() => signature.getParameters().map((p) => this.param(p, node)))
    const answer = signature.getReturnType()
    const returns = this.words(answer, node)
    const mayBeNone = answer.isUnion() && answer.types.some((t) => t.flags & TypeFlags.Undefined)
    return {
      params,
      returns: mayBeNone
        ? { either: [...(returns.either ?? [returns]), { is: 'nothing' }] }
        : returns,
    }
  }
}

/** The word of a type with no structure. */
function primitive(type) {
  if (type.flags & (TypeFlags.String | TypeFlags.TemplateLiteral)) return 'text'
  if (type.flags & (TypeFlags.Null | TypeFlags.Void | TypeFlags.Undefined | TypeFlags.Never))
    return 'nothing'
  if (type.flags & (TypeFlags.Any | TypeFlags.Unknown | TypeFlags.NonPrimitive)) return 'anything'
  return undefined
}

/** Whether a type is keyed by data: an index signature, or named keys that all hold one type (`Record`). */
function isRecord(type, checker) {
  if (type.getCallSignatures().length) return false
  const props = checker.getPropertiesOfType(type)
  if (checker.getIndexTypeOfType(type, ts.IndexKind.String)) return props.length === 0
  if (!type.aliasSymbol || isOurs(type.aliasSymbol) || !(type.objectFlags & ObjectFlags.Mapped))
    return false
  const held = new Set(props.map((p) => checker.typeToString(checker.getTypeOfSymbol(p))))
  return held.size === 1 && nameOf(type) !== 'Omit' && nameOf(type) !== 'Pick'
}

/** Whether a type asks for a method, as what a rule is handed as does (`{ check: () => void }`). */
const hasMethod = (type, checker, node) =>
  checker
    .getPropertiesOfType(type)
    .some((p) => checker.getTypeOfSymbolAtLocation(p, node).getCallSignatures().length > 0)
