#!/usr/bin/env node
/**
 * The extractor of ADR-027 clause 3 (plan 0686, task 75): each dialect's rule-writing API, read from
 * its TypeScript builders by TypeScript's checker, written as `native/api/<dialect>.json` in the
 * format `eess-api/1`, which `native/api/eess-api-1.schema.json` defines.
 *
 *   npm run generate:api        write the descriptions, then every host's builders from them
 *   npm run check:api           the gate: extract again, generate again, fail on a difference
 *
 * It reads the packages' own sources (`core` as the kernel, then `ts`, `md`, `gherkin`, `mermaid`,
 * `crossvalidate`) as one program (`recorders.mjs`), each package's name resolved to its `src`: what
 * it writes depends on no build, so a stale `dist` cannot hide a change. Per package:
 * - **step classes**: each class declared with the recorder's `steps` (`nativeSteps(Class)`), each of
 *   its public methods, its role (`step`, `value`, `terminal`, `query`) and, where the source says it, its
 *   kind: the steps every builder shares, in the kernel's reading (`read_rule_steps`), those that set the
 *   rule up (`SETUP`), and those whose body adds a predicate, a condition or either (`addPredicate`,
 *   `addCondition`, `dualUse`);
 * - **functions**: each function or value a package entry point exports (its `exports`, less
 *   `./internal` and `./cli`) that the recorder writes into a plan, with the `name` and `from` the
 *   recorder writes, as literals of the source, and the entry points that export it. A function
 *   records where a recorder's call names it: in its own body, in what it calls or constructs up to
 *   `DOWN` calls down, or as the wrapper its value is made by;
 * - **re-exports** (another package's functions, described there) and **unrecorded** exports (what no
 *   plan holds), by name;
 * - **option shapes**: each named object type of data a described parameter takes, or a function judged at
 *   the call answers.
 * Each callable has its parameters (each type as TypeScript's text and in eess's words,
 * `vocabulary.mjs`; optional, rest, default), what it returns, its type parameters, overloads and doc
 * comment.
 *
 * **What it knows it cannot read it refuses**: an entry point with no source, a namespace one exports, a
 * class that extends a step class and records no step, a public member of a step class that is no method,
 * a method that says nothing of what it returns, a recorded name that is no literal, a recorded name no
 * described callable carries, a type no word says. The gate fails on a refusal, and nothing is written.
 * What it passes over without knowing is for the two tests that read no TypeScript: `api.test.mjs`, over
 * the recorded plans, and `built.test.mjs`, over the built packages.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { Vocabulary, symbolOf } from './vocabulary.mjs'
import { elementsNamed } from './python-elements.mjs'
import {
  DIALECT_OF,
  PACKAGES,
  ROOT,
  at,
  byText,
  callsUnder,
  entryPoints,
  isFunctionLikeWithBody,
  manifestOf,
  moduleKey,
  programOf,
  recordingSites,
  resolved,
  stepClassesOf,
  terminals,
} from './recorders.mjs'

/**
 * The steps every builder shares, in the kernel's reading (`read_rule_steps` in
 * `eess-kernel-native/src/recorded_rule.rs`; `scripts/api/api.test.mjs` holds this map to it).
 */
export const SHARED_KINDS = {
  that: 'phase',
  and: 'phase',
  should: 'phase',
  andShould: 'phase',
  because: 'metadata',
  rule: 'metadata',
  excluding: 'exclusion',
  expectEmpty: 'declaration',
  expectNonEmpty: 'declaration',
  expectAllExcluded: 'declaration',
}

/**
 * The steps that set a rule up, `<dialect> <class>.<step>`: what it compares, how strictly, how its subjects
 * are told apart or shown. They select nothing, and a rule of these alone asserts nothing, so no engine
 * can give them another kind. A name here that is no step is itself a refusal.
 */
export const SETUP = new Set([
  'eess-ts CallRuleBuilder.identifiedByArg',
  'eess-ts CrossLayerBuilder.layer',
  'eess-ts CrossLayerBuilder.mapping',
  'eess-ts CrossProjectBuilder.distinctKeysOn',
  'eess-ts CrossProjectBuilder.side',
  'eess-ts DuplicateBodiesBuilder.minDistinctVocabulary',
  'eess-ts DuplicateBodiesBuilder.withMinSimilarity',
  'eess-ts InconsistentSiblingsBuilder.forPattern',
  'eess-ts MappedCrossLayerBuilder.forEachPair',
  'eess-ts RuleDeclaration.asSeverity',
  'eess-ts SliceRuleBuilder.assignedFrom',
  'eess-ts SliceRuleBuilder.matching',
  'eess-ts SmellBuilder.groupByFolder',
  'eess-ts SmellBuilder.ignorePaths',
  'eess-ts SmellBuilder.ignoreTests',
  'eess-ts SmellBuilder.inFolder',
  'eess-ts SmellBuilder.minLines',
])

/** The steps that declare what is so of the rule's project and are not every builder's, named as in `SETUP`. */
const DECLARES = new Set([
  'eess-ts ModuleRuleBuilder.expectMissing',
  'eess-ts PairFinalBuilder.expectMissing',
  'eess-ts SliceRuleBuilder.expectMissing',
])

/** What a step is, by the builder's method its body calls to add it (each `RuleBuilder`'s own). */
const ADDS = { addPredicate: 'filter', addCondition: 'condition', dualUse: 'dual' }

/** The dialects whose engine says what kind each step is, for the TypeScript body only copies the builder. */
const KINDS_OF = ['eess-md', 'eess-gherkin', 'eess-mermaid']
/** The kinds an engine gives its steps, which its own `tests/step_kinds.rs` writes from what it reads. */
const kindsOf = (dialect) => `native/crates/${dialect}-native/steps.json`
/** Those kinds, by `<dialect> <class>.<step>`. */
const ENGINES = new Map(
  KINDS_OF.flatMap((dialect) =>
    JSON.parse(readFileSync(join(ROOT, kindsOf(dialect)), 'utf8')).steps.map((s) => [
      `${dialect} ${s.class}.${s.name}`,
      s.kind,
    ]),
  ),
)

/** The entry points no rule is written from: the family's own plumbing, and a command. */
export const NOT_AN_API = new Set(['./internal', './cli'])

/**
 * The names the recorder writes that no entry point exports, each with why: what eess's own code asks
 * the engine by, never what an author writes. A name here that nothing records is itself a refusal.
 */
export const RECORDED_INSIDE = new Map([
  ['kernel matchSelections', "/internal's: what the dialects' correspondences are matched by"],
  ['eess-ts atPath', "a preset's own selector, made inside its call (`presets/shared.ts`)"],
  ['eess-md testInSections', "how the engine is asked `sectionsInSection()`'s test"],
  ['eess-md testDocument', "how the engine is asked a document predicate's test"],
])

/**
 * The types of the API that no entry point exports, each with why. An author who annotates a function has a name for
 * every other type a description has.
 */
export const NOT_EXPORTED = new Map([
  [
    'OrphanExclusionOptions',
    "eess-ts's `orphanExclusions()` takes it as an object an author writes out",
  ],
  [
    'PairConditionContext',
    "what a pair condition of an author's is told (eess-ts), read from the condition it is written in",
  ],
])

/**
 * What a function of the author's answers, where its declaration says `unknown`: by the shape and the function, the
 * type its doc names. TypeScript leaves it open, for the engine checks each answer whatever its type said; another
 * host's author has that type to write by.
 */
export const MEANT = new Map([['CodeBlockParser.parse', 'CodeBlockVerdict']])

/** How many calls (or `new`s) down from an exported function what it records is looked for. */
const DOWN = 3

/** The dialects whose elements are not described: no host but TypeScript writes their rules (plan 0686, out of scope). */
const NO_ELEMENTS = new Set(['eess-ts'])

/**
 * The fields of an element that TypeScript's runtime holds as its own object, and that the engine sends no host with
 * the element: `<element>.<field>`, each with why. A document's text and model, which TypeScript reads from the engine
 * when code asks, are none of these: another host is handed them with the document (plan 0686, task 83; bug 1015).
 * A field that is a function, or a tree of another package (mdast's `Root`), is TypeScript's alone by what it is, and
 * is not named here. A name here that is no field is itself a refusal.
 */
export const READ_BY_TYPESCRIPT = new Map([
  [
    'ArchClass.project',
    'the diagram the class is drawn in, which TypeScript holds as its own object',
  ],
  [
    'ArchClass.node',
    "the class as the grammar's tree has it, which TypeScript holds as its own object",
  ],
])

const doc = (checker, symbol) =>
  ts.displayPartsToString(symbol?.getDocumentationComment(checker) ?? []).trim()
const withDoc = (d) => (d ? { doc: d } : {})
const withElements = (elements) => (elements.length ? { elements } : {})

/** The checker's text of a type, with no `import("…")` qualifiers. */
const text = (checker, type, node) =>
  checker
    .typeToString(
      type,
      node,
      ts.TypeFormatFlags.NoTruncation |
        ts.TypeFormatFlags.UseFullyQualifiedType |
        ts.TypeFormatFlags.WriteArrowStyleSignature,
    )
    .replace(/import\("[^"]*"\)\./g, '')

const without = (o, ...keys) =>
  Object.fromEntries(Object.entries(o).filter(([k]) => !keys.includes(k)))

/** A type's parts, `undefined` aside: an optional value's type is the value's. */
const parts = (type) =>
  type.isUnion() ? type.types.filter((t) => !(t.flags & ts.TypeFlags.Undefined)) : [type]

/** The types whose values a plan writes as they are, whatever made them. */
const PRIMITIVE =
  ts.TypeFlags.StringLike |
  ts.TypeFlags.NumberLike |
  ts.TypeFlags.BooleanLike |
  ts.TypeFlags.Void |
  ts.TypeFlags.Undefined |
  ts.TypeFlags.Null |
  ts.TypeFlags.Never

/** Whether a value of a type is plain data, or a list of it: a plan holds it, never the call that made it. */
const isData = (checker, type) =>
  Boolean(type.flags & PRIMITIVE) || checker.isArrayType(type) || checker.isTupleType(type)

/** The extraction of one package, on the shared program. */
class Package {
  constructor(shared, pkg, dialect) {
    Object.assign(this, shared, { pkg, dialect, shapes: new Map() })
    this.vocabulary = new Vocabulary({
      checker: shared.checker,
      made: shared.made,
      elements: shared.elements,
      rules: shared.rules,
      ref: (symbol) => this.named(symbol),
      step: (type, node) => {
        const cls = this.stepClassOf(type)
        return cls && this.classOf(cls, type, node)
      },
      shape: (type, node) => this.shapeOf(type, node),
      param: (p, node) => this.paramOf(p, node),
      takes: (type) => this.takes(type),
      handed: (read) => this.takenBy(undefined, read),
    })
    this.files = shared.sources.filter((f) =>
      f.fileName.startsWith(join(ROOT, 'packages', pkg, 'src/')),
    )
  }

  /**
   * Runs `read` with `taker` (a method, a function, an option shape) as what takes each type it meets
   * (`taken`); with none, nothing does: what a callable answers, and what a caller's function is handed.
   */
  takenBy(taker, read) {
    const before = this.taker
    this.taker = taker
    try {
      return read()
    } finally {
      this.taker = before
    }
  }

  takes(type) {
    if (!this.taker) return
    const takers = this.taken.get(type) ?? new Set()
    this.taken.set(type, takers.add(`${this.dialect} ${this.taker}`))
  }

  /** A type or class by its name, and its dialect where another package declares it. */
  named(symbol) {
    const pkg = moduleKey(symbol.declarations?.[0].getSourceFile().fileName ?? '')?.split(':')[0]
    return {
      name: this.exportedName(symbol),
      ...(pkg && pkg !== this.pkg ? { dialect: DIALECT_OF.get(pkg) } : {}),
    }
  }

  /** The name an author has for a type: an entry point's, which may export it by another than it is declared by. */
  exportedName(symbol) {
    const name = this.typeNames.get(symbol)
    // A builder's class has the name its description gives it, whichever class of the package's it is.
    if (name === undefined && !this.stepClasses.has(symbol)) this.unexported.add(symbol)
    return name ?? symbol.getName()
  }

  /** A class reference: which description holds it. */
  classRef(symbol, typeArgs = []) {
    const known = this.stepClasses.has(symbol)
    return {
      ...this.named(symbol),
      ...(known ? {} : { described: false }),
      ...(typeArgs.length ? { typeArgs } : {}),
    }
  }

  /** The step class a type is an instance of, where it is one. */
  stepClassOf(type) {
    const [t, more] = parts(type)
    if (!t || more) return undefined
    const symbol = (t.target ?? t).getSymbol()
    return symbol && this.stepClasses.has(symbol) ? symbol : undefined
  }

  /** Whether a type is a step class's instance or extends one. */
  isStepInstance(type) {
    const queue = [type]
    const seen = new Set()
    while (queue.length) {
      const t = queue.pop()
      if (!t || seen.has(t)) continue
      seen.add(t)
      if (t.isUnionOrIntersection()) {
        queue.push(...t.types)
        continue
      }
      if (this.stepClassOf(t)) return true
      const target = t.target ?? t
      if (
        target.flags & ts.TypeFlags.Object &&
        target.objectFlags & ts.ObjectFlags.ClassOrInterface
      )
        queue.push(...this.checker.getBaseTypes(target))
    }
    return false
  }

  /** A type as the description writes it: TypeScript's text, beside what `words` says of it. */
  written(type, node, words) {
    return { ts: text(this.checker, type, node), ...words }
  }

  /**
   * The type of a parameter or a field: TypeScript's text and the vocabulary's words
   * (`vocabulary.mjs`), or the step class it is an instance of.
   */
  typeOf(type, node) {
    return this.written(type, node, this.wordsOf(type, node))
  }

  wordsOf(type, node) {
    try {
      return this.vocabulary.words(type, node)
    } catch (error) {
      this.refuse(
        node,
        `${error instanceof Error ? error.message : String(error)}: teach scripts/api/vocabulary.mjs its word, or name it in UNTYPED there with why`,
      )
      return {}
    }
  }

  classOf(cls, type, node) {
    const args = type.aliasTypeArguments ?? this.checker.getTypeArguments(parts(type)[0])
    return this.classRef(
      cls,
      this.takenBy(undefined, () => args.map((a) => this.typeOf(a, node))),
    )
  }

  /**
   * What a callable returns: the builder it is called on, a step class, or what a plan holds the call's
   * answer as (`value`); TypeScript's text alone where a rule holds none of it (a query's answer). What the
   * engine `judged` at the call has the words of any type: they are all a host has to hand it back by.
   */
  returnOf(type, node, { self = false, judged = false }) {
    if (judged) return this.takenBy(undefined, () => this.typeOf(type, node))
    const out = this.written(type, node, {})
    if (self && (type.isThisType === true || out.ts === 'this')) return { ...out, self: true }
    const cls = this.stepClassOf(type)
    if (cls) return { ...out, class: this.classOf(cls, type, node) }
    const [made, more] = parts(type)
    const symbol = made && !more && symbolOf(this.checker.getAwaitedType(made) ?? made)
    if (!symbol || !this.made.has(symbol)) {
      // A function of eess's, which an author gives where one of theirs would stand (`longestOf()`).
      const [signature, another] = made && !more ? made.getCallSignatures() : []
      return signature && !another
        ? { ...out, ...this.takenBy(undefined, () => this.wordsOf(made, node)) }
        : out
    }
    const { value, promise } = this.takenBy(undefined, () => this.wordsOf(made, node))
    return { ...out, ...(promise ? { promise } : { value }) }
  }

  typeParamsOf(decls) {
    const written = (key, node, tp) =>
      node ? { [key]: { ts: text(this.checker, this.checker.getTypeAtLocation(node), tp) } } : {}
    const out = (decls ?? []).map((tp) => ({
      name: tp.name.text,
      ...written('constraint', tp.constraint, tp),
      ...written('default', tp.default, tp),
    }))
    return out.length ? { typeParams: out } : {}
  }

  /**
   * An object of data and of functions the caller writes: a named type of eess's is recorded once, as
   * its declaration has it, and answered by name; one written where it is used is its fields. A key that
   * is a symbol is a brand eess's own function puts on what it makes, never an option.
   */
  shapeOf(type, node) {
    const checker = this.checker
    if (!(type.flags & (ts.TypeFlags.Object | ts.TypeFlags.Intersection))) return undefined
    const fieldsOf = (t, of) =>
      checker
        .getPropertiesOfType(t)
        .filter((f) => !f.escapedName.startsWith('__@'))
        .map((f) => ({
          name: f.getName(),
          ...withDoc(doc(checker, f)),
          type: this.meant(
            `${of}.${f.getName()}`,
            this.typeOf(checker.getTypeOfSymbolAtLocation(f, node), node),
            node,
          ),
          ...(f.flags & ts.SymbolFlags.Optional ? { optional: true } : {}),
        }))
    const named = symbolOf(type)
    const decl = named?.declarations?.find(
      (d) =>
        (ts.isInterfaceDeclaration(d) || ts.isTypeAliasDeclaration(d)) &&
        moduleKey(d.getSourceFile().fileName),
    )
    if (named?.declarations?.some(ts.isClassLike)) return undefined
    if (!decl) return fieldsOf(type)
    const name = this.exportedName(named)
    const file = relative(ROOT, decl.getSourceFile().fileName)
    const before = this.shapes.get(name)
    if (before && before.file !== file)
      this.refuse(node, `two option shapes are named ${name}: ${before.file} and ${file}`)
    if (!before) {
      const shape = {
        name,
        ...withDoc(doc(checker, named)),
        file,
        ...this.typeParamsOf(decl.typeParameters),
      }
      this.shapes.set(name, shape)
      shape.fields = this.takenBy(`the shape ${name}`, () =>
        fieldsOf(checker.getDeclaredTypeOfSymbol(named), name),
      )
    }
    return name
  }

  /** The type of a shape's field, with what its function answers said where `MEANT` says it. */
  meant(at, type, node) {
    const name = MEANT.get(at)
    if (name === undefined) return type
    this.answered.add(at)
    const [symbol] = [...this.typeNames].find(([, exported]) => exported === name) ?? []
    if (!symbol) {
      this.refuse(node, `MEANT says ${at}() answers ${name}, which no entry point exports`)
      return type
    }
    const says = this.wordsOf(this.checker.getDeclaredTypeOfSymbol(symbol), node)
    const { params, returns } = type.function
    const said = JSON.parse(JSON.stringify(returns), (_, v) => (v?.is === 'anything' ? says : v))
    if (JSON.stringify(said) === JSON.stringify(returns))
      this.refuse(node, `MEANT says what ${at}() answers, and its declaration does: take it out`)
    return { ...type, function: { params, returns: said } }
  }

  /**
   * What the engine hands a caller's function of this package's (`elements`): each element a step class selects, and
   * each record one holds, field by field, as its TypeScript interface says it. A field only TypeScript has is marked
   * (`host`); a type no record can say is refused.
   */
  elementsOf(given) {
    const records = new Map()
    const queue = [...this.elements]
      .filter((symbol) => this.declaredHere(symbol))
      .map((symbol) => ({ symbol, name: this.typeNames.get(symbol) ?? symbol.getName() }))
      .filter(({ name }) => given.includes(name))
      .sort((a, b) => byText(a.name, b.name))
    const node = this.files[0]
    while (queue.length) {
      const { symbol, type, parts, name } = queue.shift()
      if (records.has(name)) continue
      const declared = type ?? (parts ? undefined : this.checker.getDeclaredTypeOfSymbol(symbol))
      const record = { name, ...withDoc(symbol ? doc(this.checker, symbol) : '') }
      records.set(name, record)
      record.fields = this.fieldsOfRecord(name, parts ?? [declared], node, queue)
    }
    for (const key of READ_BY_TYPESCRIPT.keys()) {
      const [of, field] = key.split('.')
      const held = records.get(of)
      if (this.typeNamesHas(of) && !held?.fields.some((f) => f.name === field))
        this.refuse(
          node,
          `READ_BY_TYPESCRIPT names ${key}, which is no field of an element: take it out`,
        )
    }
    return [...records.values()]
  }

  /**
   * The fields of a record, or of one that is any of several (`parts`: a union told apart by a field of texts): each
   * field of any part, `optional` where a part has none of it.
   */
  fieldsOfRecord(name, parts, node, queue) {
    const { checker } = this
    const names = []
    for (const part of parts)
      for (const f of checker.getPropertiesOfType(part))
        if (!f.escapedName.startsWith('__@') && !names.includes(f.getName()))
          names.push(f.getName())
    return names.map((field) => {
      const held = parts.map((part) => checker.getPropertyOfType(part, field))
      const types = held.filter(Boolean).map((f) => checker.getTypeOfSymbolAtLocation(f, node))
      const lacking = held.some((f) => !f || f.flags & ts.SymbolFlags.Optional)
      return this.elementField(name, held.find(Boolean), types, lacking, node, queue)
    })
  }

  /** Whether one of this package's files declares a symbol. */
  declaredHere(symbol) {
    return (symbol.declarations ?? []).some((d) => this.files.includes(d.getSourceFile()))
  }

  /** Whether this package's elements have one of a name. */
  typeNamesHas(name) {
    return [...this.elements].some((s) => this.declaredHere(s) && this.typeNames.get(s) === name)
  }

  /** One field of a record: its words, `optional` where it may be `null` or left out, `host` where only TypeScript has it. */
  elementField(of, f, types, lacking, node, queue) {
    const { checker } = this
    const none = ts.TypeFlags.Undefined | ts.TypeFlags.Null
    const all = types.flatMap((t) => (t.isUnion() ? t.types : [t]))
    const kept = [...new Set(all.filter((t) => !(t.flags & none)))]
    const optional = lacking || kept.length < new Set(all).size
    const key = `${of}.${f.getName()}`
    const head = { name: f.getName(), ...withDoc(doc(checker, f)) }
    const said = { ts: [...new Set(types.map((t) => text(checker, t, node)))].join(' | ') }
    const tail = optional ? { optional: true } : {}
    if (READ_BY_TYPESCRIPT.has(key) || kept.some((t) => this.isTypeScripts(t)))
      return { ...head, type: { ...said, is: 'anything' }, ...tail, host: 'typescript' }
    try {
      return { ...head, type: { ...said, ...this.recordWords(kept, key, queue) }, ...tail }
    } catch (error) {
      this.refuse(node, `${key}: ${error instanceof Error ? error.message : String(error)}`)
      return { ...head, type: { ...said, is: 'anything' }, ...tail }
    }
  }

  /** Whether a value of a type is one no engine sends as data: a function, or an object of another package's. */
  isTypeScripts(type) {
    if (this.checker.isArrayType(type) || this.checker.isTupleType(type))
      return this.checker.getTypeArguments(type).some((t) => this.isTypeScripts(t))
    if (type.isUnion()) return type.types.some((t) => this.isTypeScripts(t))
    if (type.getCallSignatures().length > 0) return true
    const symbol = symbolOf(type)
    const files = (symbol?.declarations ?? []).map((d) => d.getSourceFile().fileName)
    return files.some((file) => /[/]node_modules[/](?!typescript[/])/.test(file))
  }

  /** Whether a field of a record is a text that says which of several records it is. */
  tells(type, f) {
    const held = this.checker.getTypeOfSymbol(f)
    return held.isStringLiteral()
  }

  /** The alias that names a union of exactly these types, where the package declares one. */
  aliasOf(kept) {
    for (const file of this.files)
      for (const statement of file.statements) {
        if (!ts.isTypeAliasDeclaration(statement)) continue
        const type = this.checker.getTypeAtLocation(statement.name)
        if (
          type.isUnion() &&
          type.types.length === kept.length &&
          kept.every((t) => type.types.includes(t))
        )
          return this.checker.getSymbolAtLocation(statement.name)
      }
    return undefined
  }

  /** The words of what a record's field holds, the parts of a union given apart: data, or a record of it. */
  recordWords(kept, key, queue) {
    const { checker } = this
    const flag = ts.TypeFlags.BooleanLike
    if (kept.every((t) => t.isStringLiteral()))
      return { oneOf: kept.map((t) => t.value).sort(byText) }
    if (kept.every((t) => t.flags & flag)) return { is: 'flag' }
    const [owner, field] = key.split('.')
    const placed = owner + field[0].toUpperCase() + field.slice(1)
    if (kept.length !== 1) {
      // Several records told apart by a field of texts (`outcome`, `kind`) are one, each other field there or not.
      const told = kept.every(
        (t) =>
          t.flags & ts.TypeFlags.Object &&
          checker.getPropertiesOfType(t).some((f) => this.tells(t, f)),
      )
      if (!told) throw new Error('a value of several types, which no record says')
      const alias = kept[0].aliasSymbol ?? this.aliasOf(kept)
      const known = alias && (this.typeNames.get(alias) ?? alias.getName())
      // A name an author writes dicts by (`MEANT`: what a parser answers) is theirs: its record is named by its place.
      const name = known && ![...MEANT.values()].includes(known) ? known : placed
      queue.push({ parts: kept, name })
      return { element: { name } }
    }
    const [type] = kept
    if (type.flags & ts.TypeFlags.StringLike) return { is: 'text' }
    if (type.flags & ts.TypeFlags.Number) return { is: 'number' }
    const inner = (t, at) => {
      const none = ts.TypeFlags.Undefined | ts.TypeFlags.Null
      if (t.isUnion() && t.types.some((x) => x.flags & none))
        throw new Error('a list or a map of values that may be none, which no record says')
      return this.recordWords(t.isUnion() ? t.types : [t], at, queue)
    }
    if (checker.isArrayType(type) || checker.isTupleType(type)) {
      const items = new Set(checker.getTypeArguments(type))
      if (items.size !== 1) throw new Error('a list of several types, by place')
      return { list: inner([...items][0], key) }
    }
    const index = checker.getIndexTypeOfType(type, ts.IndexKind.String)
    if (index && checker.getPropertiesOfType(type).length === 0)
      return { map: { values: inner(index, key) } }
    if (!(type.flags & (ts.TypeFlags.Object | ts.TypeFlags.Intersection)))
      throw new Error(`no word of a record for ${checker.typeToString(type)}`)
    // A record this one holds: by the name an entry point exports, its declaration's, or its place's.
    const symbol = symbolOf(type)
    const anonymous = !symbol || ['__type', '__object'].includes(symbol.getName())
    const name = anonymous ? placed : (this.typeNames.get(symbol) ?? symbol.getName())
    if (!anonymous && !this.declaredHere(symbol)) return { element: this.named(symbol) }
    queue.push(anonymous ? { type, name } : { symbol, type, name })
    return { element: { name } }
  }

  refuse(node, why) {
    this.refusals.push(`${at(node)}: ${why}`)
  }

  /**
   * A parameter, its name as an author reads it (a leading `_` says only that the body does not read it).
   * A rest parameter's type is that of each argument: a host has its own word for the list.
   */
  paramOf(p, node) {
    const decl = p.valueDeclaration
    const param = decl && ts.isParameter(decl) ? decl : undefined
    if (param && !ts.isIdentifier(param.name))
      this.refuse(
        param,
        'a parameter is taken apart where it is declared, so it has no name for a host: name it, and take it apart in the body',
      )
    const type = this.checker.getTypeOfSymbolAtLocation(p, node)
    return {
      name: p.getName().replace(/^_(?=[a-z])/, ''),
      type: this.typeOf(param?.dotDotDotToken ? this.eachOf(type, param) : type, node),
      ...(param && (param.questionToken || param.initializer) ? { optional: true } : {}),
      ...(param?.dotDotDotToken ? { rest: true } : {}),
      ...(param?.initializer ? { default: param.initializer.getText() } : {}),
    }
  }

  /** The type of each argument of a rest parameter, whose own type is their list. */
  eachOf(type, param) {
    if (this.checker.isArrayType(type)) return this.checker.getTypeArguments(type)[0]
    this.refuse(
      param,
      'a rest parameter is no list of one type, so no word says what an argument is',
    )
    return type
  }

  /** What each signature of a callable returns. */
  returnTypes(symbol, node) {
    return this.checker
      .getTypeOfSymbolAtLocation(symbol, node)
      .getCallSignatures()
      .map((s) => s.getReturnType())
  }

  /** A callable's signatures: one is written inline, several as overloads. */
  callable(symbol, node, how = {}) {
    const checker = this.checker
    const signatures = checker
      .getTypeOfSymbolAtLocation(symbol, node)
      .getCallSignatures()
      .map((s) => ({
        ...withDoc(ts.displayPartsToString(s.getDocumentationComment(checker)).trim()),
        ...this.typeParamsOf(s.getDeclaration()?.typeParameters),
        params: s.getParameters().map((p) => this.paramOf(p, node)),
        returns: this.returnOf(s.getReturnType(), node, how),
      }))
    const own = doc(checker, symbol)
    if (signatures.length !== 1)
      return { ...withDoc(own), ...(signatures.length ? { overloads: signatures } : {}) }
    return { ...withDoc(own || signatures[0].doc), ...without(signatures[0], 'doc') }
  }

  /**
   * The methods of an object that is no class, each starting a rule (eess-ts's `smells` and what
   * `within()` returns: `smells.duplicateBodies(p)`, `within(s).functions()`), where every member
   * is one; `undefined` otherwise.
   */
  membersOf(type, node) {
    if (!type || type.isUnion() || !(type.flags & ts.TypeFlags.Object) || this.stepClassOf(type))
      return undefined
    const props = this.checker.getPropertiesOfType(type)
    const starts = (p) => {
      const returns = this.returnTypes(p, node)
      return returns.length > 0 && returns.every((t) => this.isStepInstance(t))
    }
    return props.length > 0 && props.every(starts) ? props : undefined
  }
}

function isHidden(member) {
  const mods = ts.getCombinedModifierFlags(member)
  const hidden = ts.ModifierFlags.Private | ts.ModifierFlags.Protected | ts.ModifierFlags.Static
  return (mods & hidden) !== 0 || ts.isPrivateIdentifier(member.name)
}

/**
 * What a builder asks its engine of as it is written: each `refusedAtCall(builder, '<name>', args)` of the package, by the
 * step (`<class>.<name>`, on a chain) or the function (`<name>`, on none) it is about. `refuseUnasked` holds that each is
 * described.
 */
function askedOf(p) {
  const asked = new Map()
  for (const file of p.files)
    for (const call of callsUnder(file)) {
      if (!ts.isIdentifier(call.expression) || call.expression.text !== 'refusedAtCall') continue
      const [on, name] = call.arguments
      const cls = ts.findAncestor(call, ts.isClassDeclaration)?.name?.text
      const own = on.kind === ts.SyntaxKind.ThisKeyword
      if (!ts.isStringLiteral(name) || (own ? !cls : on.getText() !== 'undefined'))
        p.refuse(
          call,
          'what the engine is asked of here cannot be read: write `refusedAtCall(this, …)` in a builder, or `refusedAtCall(undefined, …)`, and the name as a literal',
        )
      else asked.set(own ? `${cls}.${name.text}` : name.text, call)
    }
  return asked
}

/** Every step or function the source asks the engine of that no description has. */
function refuseUnasked(p, { classes, functions }) {
  const described = new Set([
    ...functions.map((f) => f.plan?.name ?? f.name),
    ...classes.flatMap((c) => c.methods.map((m) => `${c.name}.${m.name}`)),
  ])
  for (const [name, call] of p.asked)
    if (!described.has(name))
      p.refuse(
        call,
        `${name} is asked of the engine here, and the description of ${p.dialect} has none`,
      )
}

/**
 * A step's kind: a shared step's, `setup` (`SETUP`), a declaration's (`DECLARES`), the engine's (`ENGINES`), or what its body adds (a
 * predicate, a condition, or a check of a correspondence, which is a condition); none where none of these says it.
 */
function kindOf(p, cls, name, body) {
  if (Object.hasOwn(SHARED_KINDS, name)) return SHARED_KINDS[name]
  const key = `${p.dialect} ${cls}.${name}`
  if (SETUP.has(key)) return 'setup'
  if (DECLARES.has(key)) return 'declaration'
  if (ENGINES.has(key)) return ENGINES.get(key)
  const adds = new Set(
    callsUnder(body)
      .map((c) => c.expression)
      .filter((e) => ts.isPropertyAccessExpression(e))
      .filter((e) => e.expression.kind === ts.SyntaxKind.ThisKeyword)
      .filter((e) => Object.hasOwn(ADDS, e.name.text))
      .map((e) => ADDS[e.name.text]),
  )
  // A correspondence's check: its body adds it to the builder's own list, and the kernel reads it as one
  // (`check_of` in `eess-kernel-native/src/host_rule.rs`).
  const checks = callsUnder(body)
    .map((c) => c.expression)
    .filter((e) => ts.isPropertyAccessExpression(e) && e.name.text === 'push')
    .map((e) => e.expression)
    .filter((e) => ts.isPropertyAccessExpression(e) && e.name.text === '_checks')
    .some((e) => e.expression.kind === ts.SyntaxKind.ThisKeyword)
  if (checks) adds.add('condition')
  return adds.size > 1 ? 'dual' : [...adds][0]
}

/**
 * The public members of a class, its constructor aside, that are no method: a property (an arrow, say),
 * a getter, an index signature, a property the constructor declares. A builder's step is a method, which
 * alone the recorder wraps, so the first of these on a step class is a mistake or a gap.
 */
const membersNoMethod = (decl) =>
  decl.members.flatMap((m) => {
    if (ts.isConstructorDeclaration(m))
      return m.parameters.filter((q) => ts.isParameterPropertyDeclaration(q, m) && !isHidden(q))
    if (ts.isMethodDeclaration(m) || ts.isClassStaticBlockDeclaration(m)) return []
    if (ts.isSemicolonClassElement(m)) return []
    return ts.isIndexSignatureDeclaration(m) || !isHidden(m) ? [m] : []
  })

const publicMethods = (decl) =>
  decl.members.filter((m) => ts.isMethodDeclaration(m) && m.body && !isHidden(m))

function describeClass(p, symbol, decl) {
  const checker = p.checker
  const cls = symbol.getName()
  for (const m of membersNoMethod(decl))
    p.refuse(
      m,
      `${cls}'s ${m.name?.getText() ?? 'index signature'} is public and no method, and only a method is a step: write it as one, or hide it`,
    )
  const methods = []
  for (const member of publicMethods(decl)) {
    const method = checker.getSymbolAtLocation(member.name)
    const name = method.getName()
    const by = `${cls}.${name}`
    const c = p.takenBy(by, () => p.callable(method, member, { self: true }))
    const returns = p.returnTypes(method, member)
    if (returns.some((t) => t.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown)))
      p.refuse(
        member,
        `${by}() says nothing of what it returns, so it may be a step or an answer: declare its return type`,
      )
    const returnsStep = returns.every((t) => t.isThisType === true || p.isStepInstance(t))
    const role = p.terminals.has(name) ? 'terminal' : returnsStep ? 'step' : 'query'
    const kind = role === 'step' ? kindOf(p, cls, name, member.body) : undefined
    const described = {
      name,
      ...withDoc(c.doc),
      role,
      ...(kind ? { kind } : {}),
      ...(p.asked.has(by) ? { asked: true } : {}),
      ...without(c, 'doc'),
    }
    methods.push(described)
    if (role === 'query') p.unsettled.push({ described, by: `${p.dialect} ${by}`, returns })
  }
  const hidden = decl.members.filter(
    (m) => ts.isMethodDeclaration(m) && m.body && isHidden(m),
  ).length
  const bases = (decl.heritageClauses ?? [])
    .filter((h) => h.token === ts.SyntaxKind.ExtendsKeyword)
    .flatMap((h) => h.types)
    .map((t) =>
      p.classRef(
        resolved(checker, checker.getSymbolAtLocation(t.expression)),
        p.takenBy(undefined, () =>
          (t.typeArguments ?? []).map((a) => p.typeOf(checker.getTypeAtLocation(a), a)),
        ),
      ),
    )
  return {
    name: cls,
    ...withDoc(doc(checker, symbol)),
    file: relative(ROOT, decl.getSourceFile().fileName),
    ...p.typeParamsOf(decl.typeParameters),
    ...(bases.length ? { extends: bases } : {}),
    methods,
    ...(hidden ? { hiddenMethods: hidden } : {}),
  }
}

/** Every class that extends a step class and is not declared one: what it adds writes no step. */
function refuseUnrecordedClasses(p) {
  for (const file of p.files) {
    const walk = (n) => {
      if (ts.isClassLike(n)) {
        const s = n.name
          ? p.checker.getSymbolAtLocation(n.name)
          : p.checker.getTypeAtLocation(n).getSymbol()
        const adds = publicMethods(n).length + membersNoMethod(n).length > 0
        if (adds && !p.stepClasses.has(s) && p.isStepInstance(p.checker.getDeclaredTypeOfSymbol(s)))
          p.refuse(
            n,
            ts.isClassDeclaration(n) && n.name
              ? `${n.name.text} extends a step class and is not declared one: write nativeSteps(${n.name.text}) after it`
              : 'a class written as an expression extends a step class, and nativeSteps() is given none: declare it by name, then write nativeSteps() after it',
          )
      }
      ts.forEachChild(n, walk)
    }
    walk(file)
  }
}

/** What a call or a `new` runs: the function's declaration, or the class's constructor. */
function runs(checker, node) {
  if (!ts.isCallExpression(node) && !ts.isNewExpression(node)) return undefined
  const s = resolved(checker, checker.getSymbolAtLocation(node.expression))
  if (ts.isCallExpression(node)) return s?.declarations?.find((d) => isFunctionLikeWithBody(d))
  return s?.declarations?.find(ts.isClassDeclaration)?.members.find(ts.isConstructorDeclaration)
}

/**
 * The sites that record for an exported declaration named `name`: those in its own body; else,
 * at the first depth of up to `DOWN` calls or constructions down within the package that records
 * anything, those that record `name` itself (eess-gherkin's `features()` records in
 * `nativeFeatures`, a builder's entry in its constructor's helper), or the one name recorded there.
 */
function sitesFor(p, decl, name) {
  const body = ts.isFunctionDeclaration(decl) ? decl.body : decl.initializer
  if (!body) return []
  const within = (node) =>
    p.sites.filter(
      (s) =>
        s.call.getSourceFile() === node.getSourceFile() &&
        s.call.pos >= node.pos &&
        s.call.end <= node.end,
    )
  const own = within(body)
  if (own.length) return own
  const visited = new Set([body])
  let level = [body]
  for (let depth = 1; depth <= DOWN && level.length; depth++) {
    const next = []
    for (const node of level) {
      const walk = (n) => {
        const target = runs(p.checker, n)
        if (target && !visited.has(target) && p.files.includes(target.getSourceFile())) {
          visited.add(target)
          next.push(target)
        }
        ts.forEachChild(n, walk)
      }
      walk(node)
    }
    const found = next.flatMap(within)
    const named = found.filter((s) => s.name === name)
    if (named.length) return named
    // One name recorded at this depth, and another than the export's (eess-crossvalidate's
    // `defaultExtract`, judged as `mdGherkinDefaultExtract`): that is what the call records.
    if (new Set(found.map((s) => `${s.name}#${s.from}`)).size === 1) return found
    level = next
  }
  return []
}

/** The dialect that declares what an export is, where it is another package's: declared there, or a constant naming it. */
function reExportedFrom(p, decl) {
  let target = decl
  if (ts.isVariableDeclaration(decl) && decl.initializer && ts.isIdentifier(decl.initializer)) {
    const s = resolved(p.checker, p.checker.getSymbolAtLocation(decl.initializer))
    target = s?.declarations?.[0] ?? decl
  }
  const pkg = moduleKey(target.getSourceFile().fileName)?.split(':')[0]
  return pkg && pkg !== p.pkg ? DIALECT_OF.get(pkg) : undefined
}

/**
 * Every value a package's entry points export, `{ name, symbol, decl, entryPoints }`, each once: a
 * function, a constant, a class, an enum.
 */
function exportsOf(p) {
  const found = new Map()
  for (const [key, file] of entryPoints(p.pkg)) {
    if (NOT_AN_API.has(key)) continue
    const source = p.program.getSourceFile(file)
    const module = source && p.checker.getSymbolAtLocation(source)
    if (!module) {
      p.refusals.push(
        `packages/${p.pkg}/package.json: ${key} has no source at ${relative(ROOT, file)}`,
      )
      continue
    }
    for (const exported of p.checker.getExportsOfModule(module)) {
      const symbol = resolved(p.checker, exported)
      const name = exported.getName()
      const callable = symbol.flags & (ts.SymbolFlags.Function | ts.SymbolFlags.Variable)
      const other = symbol.flags & (ts.SymbolFlags.Class | ts.SymbolFlags.Enum)
      if (!callable && !other && symbol.flags & ts.SymbolFlags.ValueModule)
        p.refuse(
          exported.declarations?.[0] ?? source,
          `${key} exports the namespace ${name}, whose members no description holds: export them by name`,
        )
      if (!callable && !other) continue
      const decl =
        symbol.declarations?.find((d) => ts.isFunctionDeclaration(d) && d.body) ??
        symbol.declarations?.find((d) => ts.isVariableDeclaration(d)) ??
        symbol.declarations?.find((d) => ts.isClassDeclaration(d) || ts.isEnumDeclaration(d))
      if (!decl) {
        p.refusals.push(
          `packages/${p.pkg}/package.json: ${key} exports ${name}, declared nowhere it is read`,
        )
        continue
      }
      const id = `${name} ${decl.getSourceFile().fileName}`
      const before = found.get(id)
      if (before) before.entryPoints.push(key)
      else found.set(id, { name, symbol, decl, entryPoints: [key] })
    }
  }
  return [...found.values()]
}

/**
 * The name each type is exported by, of every package's entry points. One declared as another
 * (`type MdTaskItem = ReadBox`) names that one too, for the checker reads the type by its own name, and an
 * author has only the exported one; where the type is itself exported, its own name stands.
 */
function typeNamesOf(program, checker) {
  const own = new Map()
  const aliased = new Map()
  for (const [pkg] of PACKAGES)
    for (const [key, file] of entryPoints(pkg)) {
      if (NOT_AN_API.has(key)) continue
      const module = checker.getSymbolAtLocation(program.getSourceFile(file))
      for (const exported of checker.getExportsOfModule(module)) {
        const symbol = resolved(checker, exported)
        if (!(symbol.flags & ts.SymbolFlags.Type)) continue
        own.set(symbol, exported.getName())
        // Read from the declaration: a type made here would change the order TypeScript prints a union in.
        const alias = symbol.declarations?.find(ts.isTypeAliasDeclaration)?.type
        if (alias && ts.isTypeReferenceNode(alias) && !alias.typeArguments)
          aliased.set(
            resolved(checker, checker.getSymbolAtLocation(alias.typeName)),
            exported.getName(),
          )
      }
    }
  return new Map([...aliased, ...own])
}

/** The site an export records at: the one named as it, the only one, or the one its package names so elsewhere. */
function siteOf(p, name, decl) {
  const found = sitesFor(p, decl, name)
  const own = found.find((x) => x.name === name) ?? (found.length === 1 ? found[0] : undefined)
  if (own || found.length) return own
  // Recorded where no call from it leads (eess-ts's `smells`, whose plan's head a builder's glue
  // writes): under its own name, with the one `from` its package gives that name.
  const elsewhere = p.sites.filter((x) => x.name === name)
  return new Set(elsewhere.map((x) => x.from)).size === 1 ? elsewhere[0] : undefined
}

/** What an exported function is to a rule (the schema's `role`), or nothing: no plan holds it. */
function roleOf(p, site, returns, members) {
  if (site?.records === 'judge') return 'judge'
  if (members || (returns.length > 0 && returns.every((t) => p.isStepInstance(t)))) return 'entry'
  if (!site) return undefined
  if (site.records === 'preset' || p.presets.has(`${site.from}#${site.name}`)) return 'preset'
  // Until every parameter is read, what is no data may be a value: `settleRoles` says.
  return returns.length > 0 && returns.flatMap(parts).every((t) => isData(p.checker, t))
    ? 'query'
    : 'value'
}

const isCallable = (decl) => ts.isFunctionDeclaration(decl) || ts.isVariableDeclaration(decl)

/** Each export of a package and what it is to a rule, before any is described. */
function readExports(p) {
  return exportsOf(p).map((e) => {
    const origin = reExportedFrom(p, e.decl)
    if (origin) return { ...e, origin }
    if (!isCallable(e.decl)) return { ...e, isClass: true }
    const site = siteOf(p, e.name, e.decl)
    const own = p.checker.getTypeOfSymbolAtLocation(e.symbol, e.decl)
    const returns = p.returnTypes(e.symbol, e.decl)
    const constant = returns.length === 0
    const members = p.membersOf(
      constant ? own : returns.length === 1 ? returns[0] : undefined,
      e.decl,
    )
    return { ...e, site, own, constant, members, returns, role: roleOf(p, site, returns, members) }
  })
}

/**
 * The named types of eess's that a described function returns: what a plan holds the call's answer as.
 * What a function only hands back (`defineConfig(config)`) is made by nothing: an author writes it. What
 * the engine judged at the call is its answer, in no plan.
 */
function typesMade(p, exported) {
  return exported
    .filter((e) => e.role && e.role !== 'query' && e.role !== 'judge')
    .flatMap((e) => {
      const given = e.own
        .getCallSignatures()
        .flatMap((s) => s.getParameters())
        .map((q) => symbolOf(p.checker.getTypeOfSymbolAtLocation(q, e.decl)))
      return (e.constant ? [e.own] : e.returns)
        .flatMap(parts)
        .map((t) => p.checker.getAwaitedType(t) ?? t)
        .map(symbolOf)
        .filter((s) => isNamedByEess(s) && !p.stepClasses.has(s) && !given.includes(s))
    })
}

const isNamedByEess = (symbol) =>
  symbol?.declarations?.some(
    (d) =>
      (ts.isInterfaceDeclaration(d) || ts.isTypeAliasDeclaration(d) || ts.isClassDeclaration(d)) &&
      moduleKey(d.getSourceFile().fileName),
  )

/** The named types of eess's that a builder answers with, and a plan holds as its chain (`select()`'s). */
function typesAnswered(checker, stepClasses) {
  return [...stepClasses.values()]
    .flatMap(({ decl }) => decl.members)
    .filter((m) => ts.isMethodDeclaration(m) && !isHidden(m))
    .map((m) => checker.getSignatureFromDeclaration(m).getReturnType())
    .map(symbolOf)
    .filter((s) => isNamedByEess(s) && !stepClasses.has(s))
}

/** The element types the step classes select (`RuleBuilder<MdDocument>`), eess's own among them. */
function typesSelected(checker, stepClasses) {
  return [...stepClasses.values()]
    .flatMap(({ decl }) => decl.heritageClauses ?? [])
    .flatMap((h) => h.types)
    .flatMap((t) => t.typeArguments ?? [])
    .map((a) => checker.getTypeAtLocation(a))
    .filter((t) => !(t.flags & ts.TypeFlags.TypeParameter))
    .map(symbolOf)
    .filter(Boolean)
}

function describeFunctions(p, exported) {
  const functions = []
  const unrecorded = []
  const reExports = []
  for (const e of exported) {
    // Another package's, re-exported (eess-md's `not`, `and`, `or`, `correspondence`, plan 0089): its
    // own description holds it.
    if (e.origin) reExports.push({ name: e.name, dialect: e.origin })
    else if (e.isClass && p.stepClasses.has(e.symbol)) continue
    else if (!e.role) unrecorded.push(e.name)
    else functions.push(describeFunction(p, e))
  }
  functions.sort((a, b) => byText(a.name, b.name) || byText(a.file, b.file))
  reExports.sort((a, b) => byText(a.name, b.name))
  return { functions, reExports, unrecorded: [...new Set(unrecorded)].sort(byText) }
}

function describeFunction(
  p,
  { name, symbol, decl, entryPoints: from, site, own, constant, members, returns, role },
) {
  const c = p.takenBy(name, () => p.callable(symbol, decl, { judged: role === 'judge' }))
  const described = {
    name,
    ...withDoc(c.doc),
    role,
    ...(constant ? { constant: true } : {}),
    ...(p.asked.has(site?.name ?? name) ? { asked: true } : {}),
    file: relative(ROOT, decl.getSourceFile().fileName),
    entryPoints: from,
    ...(site ? { plan: { name: site.name, ...(site.from ? { from: site.from } : {}) } } : {}),
    ...without(c, 'doc'),
    ...(constant ? { params: [], returns: p.returnOf(own, decl, {}) } : {}),
    ...(members ? { members: members.map((m) => describeMember(p, m, decl)) } : {}),
  }
  if (role === 'value')
    p.unsettled.push({ described, by: `${p.dialect} ${name}`, returns: constant ? [own] : returns })
  return described
}

/** A method of an object that starts a rule and is no class (`smells.duplicateBodies(p)`). */
function describeMember(p, member, node) {
  const c = p.takenBy(member.getName(), () => p.callable(member, node))
  return { name: member.getName(), ...withDoc(c.doc), role: 'step', ...without(c, 'doc') }
}

/**
 * What answers its caller, and what makes a value of a plan, once every parameter and field has been read.
 *
 * - **A function** makes a `value` (its call is what a plan holds) where something takes its answer:
 *   a parameter or a field, of another callable's, of the answer's own type (`Condition`, whatever it is
 *   a condition over), or of one the answer is assignable to and that asks for something (a type whose
 *   every field is optional would take any object). Where nothing does, it is a `query`.
 * - **A builder's method** that is no step makes one where something takes a type of its answer's name and
 *   no function makes it (`select()`): `getProject()` hands back what `project()` made.
 */
function settleRoles({ checker, taken, unsettled, madeByFunction }) {
  const takers = [...taken].map(([type, by]) => ({
    type,
    by: [...by],
    asks:
      type.getCallSignatures().length > 0 ||
      checker.getPropertiesOfType(type).some((f) => !(f.flags & ts.SymbolFlags.Optional)),
  }))
  const takenFrom = (by, takes) =>
    takers.some((taker) => taker.by.some((other) => other !== by) && takes(taker))
  for (const { described, by, returns } of unsettled) {
    const answers = returns
      .flatMap(parts)
      .map((t) => checker.getAwaitedType(t) ?? t)
      .filter((t) => isNamedByEess(symbolOf(t)) || t.getCallSignatures().length > 0)
    const byName = (t) => takenFrom(by, ({ type }) => symbolOf(t) && symbolOf(t) === symbolOf(type))
    const byShape = (t) =>
      takenFrom(by, ({ type, asks }) => asks && checker.isTypeAssignableTo(t, type))
    const isValue =
      described.role === 'value'
        ? answers.some((t) => byName(t) || byShape(t))
        : answers.some((t) => byName(t) && !madeByFunction.has(symbolOf(t)))
    described.role = isValue ? 'value' : 'query'
    if (isValue) continue
    // No plan holds what a query answers: TypeScript's text is all that is said of it.
    for (const s of described.overloads ?? [described]) s.returns = { ts: s.returns.ts }
  }
}

/** Every name the recorder writes that nothing described carries, and every stale exception. */
function refuseUnattached(p, functions) {
  const carried = new Set(
    functions.flatMap((f) => [f.name, f.plan?.name, ...(f.members ?? []).map((m) => m.name)]),
  )
  const inside = new Set()
  for (const s of p.sites) {
    if (carried.has(s.name)) continue
    if (RECORDED_INSIDE.has(`${p.dialect} ${s.name}`)) inside.add(s.name)
    else
      p.refuse(
        s.call,
        `${s.name} is recorded here and no export of ${p.dialect} carries it: export it, or name it in RECORDED_INSIDE (scripts/api/extract.mjs) with why`,
      )
  }
  for (const key of RECORDED_INSIDE.keys()) {
    const [dialect, name] = key.split(' ')
    if (dialect === p.dialect && !inside.has(name))
      p.refusals.push(
        `scripts/api/extract.mjs: RECORDED_INSIDE names ${key}, which nothing records inside eess now: take it out`,
      )
  }
}

/** Every type a description names that no entry point exports, and every stale exception. */
function refuseUnexported({ unexported, refusals }) {
  const met = new Set([...unexported].map((s) => s.getName()))
  for (const s of unexported)
    if (!NOT_EXPORTED.has(s.getName()))
      refusals.push(
        `${at(s.declarations[0])}: ${s.getName()} is a type of the API and no entry point exports it, so an author has no name for it: export it, or name it in NOT_EXPORTED (scripts/api/extract.mjs) with why`,
      )
  for (const name of NOT_EXPORTED.keys())
    if (!met.has(name))
      refusals.push(
        `scripts/api/extract.mjs: NOT_EXPORTED names ${name}, which an entry point exports now, or no description has: take it out`,
      )
}

/**
 * Every package's description, the kernel's first, and what could not be read (`refusals`: where, and
 * what to do). `overlay`: texts read in place of files of the tree (`programOf`).
 */
export function extractAll(overlay) {
  const program = programOf(overlay)
  const checker = program.getTypeChecker()
  const sources = program.getSourceFiles().filter((f) => moduleKey(f.fileName))
  const refusals = []
  const classes = stepClassesOf(checker, sources)
  const recorded = recordingSites(checker, sources)
  for (const call of classes.unread)
    refusals.push(`${at(call)}: nativeSteps() is given no class of eess's that can be read`)
  for (const call of recorded.unread)
    refusals.push(
      `${at(call)}: what is recorded here has no name that can be read: give it a literal, in the call itself`,
    )
  const presets = new Set(
    recorded.sites.filter((s) => s.records === 'preset').map((s) => `${s.from}#${s.name}`),
  )
  const shared = {
    program,
    checker,
    sources,
    refusals,
    presets,
    stepClasses: classes.found,
    typeNames: typeNamesOf(program, checker),
    unexported: new Set(),
    answered: new Set(),
    taken: new Map(),
    unsettled: [],
    madeByFunction: new Set(),
    terminals: terminals(program),
    made: new Set(typesAnswered(checker, classes.found)),
    elements: new Set(typesSelected(checker, classes.found)),
    // What every rule is: the bases whose terminals run one.
    rules: [...classes.found]
      .filter(([, c]) => c.name === 'TerminalBuilder')
      .map(([symbol]) => checker.getDeclaredTypeOfSymbol(symbol)),
  }
  const packages = PACKAGES.map(([pkg, dialect]) => {
    const p = new Package(shared, pkg, dialect)
    p.sites = recorded.sites.filter((s) => p.files.includes(s.call.getSourceFile()))
    p.asked = askedOf(p)
    refuseUnrecordedClasses(p)
    const exported = readExports(p)
    for (const s of typesMade(p, exported)) shared.madeByFunction.add(s)
    return [p, exported]
  })
  for (const s of shared.madeByFunction) shared.made.add(s)
  const descriptions = packages.map(([p, exported]) => {
    const { pkg, dialect } = p
    const own = [...classes.found].filter(([, c]) => c.pkg === pkg)
    const described = own.map(([symbol, c]) => describeClass(p, symbol, c.decl))
    const { functions, reExports, unrecorded } = describeFunctions(p, exported)
    refuseUnattached(p, functions)
    refuseUnasked(p, { classes: described, functions })
    const api = {
      format: 'eess-api/1',
      dialect,
      package: manifestOf(pkg).name,
      source:
        "extracted from the TypeScript builders by TypeScript's checker (scripts/api/extract.mjs, ADR-027 clause 3), in the format native/api/eess-api-1.schema.json defines; npm run check:api fails where it differs from what they say",
      classes: described.sort((a, b) => byText(a.name, b.name)),
      functions,
      reExports,
      unrecorded,
      options: [...p.shapes.values()].sort((a, b) => byText(a.name, b.name)),
    }
    return NO_ELEMENTS.has(dialect)
      ? api
      : { ...api, ...withElements(p.elementsOf(elementsNamed(api))) }
  })
  settleRoles(shared)
  refuseUnexported(shared)
  for (const key of MEANT.keys())
    if (!shared.answered.has(key))
      refusals.push(
        `scripts/api/extract.mjs: MEANT names ${key}, which no description has: take it out`,
      )
  for (const [named, keys] of Object.entries({ SETUP, DECLARES }))
    for (const key of keys)
      if (!descriptions.some((d) => hasStep(d, key)))
        refusals.push(
          `scripts/api/extract.mjs: ${named} names ${key}, which is no step now: take it out`,
        )
  for (const key of ENGINES.keys())
    if (!descriptions.some((d) => hasStep(d, key)))
      refusals.push(
        `${kindsOf(key.split(' ')[0])}: ${key} is no step now: take it out of tests/step_kinds.rs, which writes the file`,
      )
  return { descriptions, refusals }
}

/** Whether a description has the step `<dialect> <class>.<step>`. */
function hasStep({ dialect, classes }, key) {
  const [of, cls, name] = key.split(/[ .]/)
  const own = of === dialect && classes.find((c) => c.name === cls)
  return Boolean(own && own.methods.some((m) => m.name === name && m.role === 'step'))
}

/** The text a description is written as. */
export const written = (api) => JSON.stringify(api, null, 1) + '\n'

export function counts(api) {
  const steps = api.classes.flatMap((c) => c.methods)
  return {
    classes: api.classes.length,
    methods: steps.length,
    entries: api.functions.filter((f) => f.role === 'entry').length,
    recorded: api.functions.filter((f) => f.role !== 'entry').length,
    options: api.options.length,
    kindless: steps.filter((m) => m.role === 'step' && !m.kind).length,
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const started = Date.now()
  const { descriptions, refusals } = extractAll()
  if (refusals.length) {
    console.error(
      `extract: nothing written, ${refusals.length} not read:\n  ${refusals.join('\n  ')}`,
    )
    process.exit(1)
  }
  for (const api of descriptions) {
    const out = join(ROOT, 'native/api', `${api.dialect}.json`)
    const json = written(api)
    const changed = !existsSync(out) || readFileSync(out, 'utf8') !== json
    if (changed) writeFileSync(out, json)
    const c = counts(api)
    console.log(
      `extract: ${api.dialect}: ${c.classes} classes, ${c.methods} methods, ${c.entries} entries, ${c.recorded} recorded functions, ${c.options} option shapes${changed ? ' written' : ''}`,
    )
  }
  console.log(`extract: ${((Date.now() - started) / 1000).toFixed(1)} s`)
}
