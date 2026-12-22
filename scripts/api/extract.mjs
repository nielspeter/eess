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
 *   its public methods, its role (`step`, `terminal`, `query`) and, where the source says it, its
 *   kind: the steps every builder shares, in the kernel's reading (`read_rule_steps`), and those whose
 *   body adds a predicate, a condition or either (`addPredicate`, `addCondition`, `dualUse`);
 * - **functions**: each function or value a package entry point exports (its `exports`, less
 *   `./internal` and `./cli`) that the recorder writes into a plan, with the `name` and `from` the
 *   recorder writes, as literals of the source, and the entry points that export it. A function
 *   records where a recorder's call names it: in its own body, in what it calls or constructs up to
 *   `DOWN` calls down, or as the wrapper its value is made by;
 * - **re-exports** (another package's functions, described there) and **unrecorded** exports (what no
 *   plan holds), by name;
 * - **option shapes**: each named object type of data a described parameter takes.
 * Each callable has its parameters (each type as TypeScript's text and in eess's words,
 * `vocabulary.mjs`; optional, rest, default), what it returns, its type parameters, overloads and doc
 * comment.
 *
 * **What it cannot read it refuses**, and never leaves out: an entry point with no source, a class that
 * extends a step class and records no step, a recorded name that is no literal, a recorded name no
 * described callable carries. The gate fails on a refusal, and nothing is written.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { Vocabulary, symbolOf } from './vocabulary.mjs'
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

/** What a step is, by the builder's method its body calls to add it (each `RuleBuilder`'s own). */
const ADDS = { addPredicate: 'filter', addCondition: 'condition', dualUse: 'dual' }

/** The entry points no rule is written from: the family's own plumbing, and a command. */
const NOT_AN_API = new Set(['./internal', './cli'])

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

/** How many calls (or `new`s) down from an exported function what it records is looked for. */
const DOWN = 3

const doc = (checker, symbol) =>
  ts.displayPartsToString(symbol?.getDocumentationComment(checker) ?? []).trim()
const withDoc = (d) => (d ? { doc: d } : {})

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

const PRIMITIVE =
  ts.TypeFlags.StringLike |
  ts.TypeFlags.NumberLike |
  ts.TypeFlags.BooleanLike |
  ts.TypeFlags.Void |
  ts.TypeFlags.Undefined |
  ts.TypeFlags.Null |
  ts.TypeFlags.Never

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
    })
    this.files = shared.sources.filter((f) =>
      f.fileName.startsWith(join(ROOT, 'packages', pkg, 'src/')),
    )
  }

  /** A type or class by its name, and its dialect where another package declares it. */
  named(symbol) {
    const pkg = moduleKey(symbol.declarations?.[0].getSourceFile().fileName ?? '')?.split(':')[0]
    return {
      name: symbol.getName(),
      ...(pkg && pkg !== this.pkg ? { dialect: DIALECT_OF.get(pkg) } : {}),
    }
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
      args.map((a) => this.written(a, node, {})),
    )
  }

  /**
   * What a callable returns: the builder it is called on, a step class, or what a plan holds the call's
   * answer as (`value`); TypeScript's text alone where a rule holds none of it (a query's answer).
   */
  returnOf(type, node, self) {
    const out = this.written(type, node, {})
    if (self && (type.isThisType === true || out.ts === 'this')) return { ...out, self: true }
    const cls = this.stepClassOf(type)
    if (cls) return { ...out, class: this.classOf(cls, type, node) }
    const [made, more] = parts(type)
    const symbol = made && !more && symbolOf(this.checker.getAwaitedType(made) ?? made)
    if (!symbol || !this.made.has(symbol)) return out
    const { value, promise } = this.wordsOf(made, node)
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
    const fieldsOf = (t) =>
      checker
        .getPropertiesOfType(t)
        .filter((f) => !f.escapedName.startsWith('__@'))
        .map((f) => ({
          name: f.getName(),
          ...withDoc(doc(checker, f)),
          type: this.typeOf(checker.getTypeOfSymbolAtLocation(f, node), node),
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
    const name = named.getName()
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
      shape.fields = fieldsOf(checker.getDeclaredTypeOfSymbol(named))
    }
    return name
  }

  refuse(node, why) {
    this.refusals.push(`${at(node)}: ${why}`)
  }

  /** A parameter, its name as an author reads it: a leading `_` says only that the body does not read it. */
  paramOf(p, node) {
    const decl = p.valueDeclaration
    const param = decl && ts.isParameter(decl) ? decl : undefined
    return {
      name: p.getName().replace(/^_(?=[a-z])/, ''),
      type: this.typeOf(this.checker.getTypeOfSymbolAtLocation(p, node), node),
      ...(param && (param.questionToken || param.initializer) ? { optional: true } : {}),
      ...(param?.dotDotDotToken ? { rest: true } : {}),
      ...(param?.initializer ? { default: param.initializer.getText() } : {}),
    }
  }

  /** What each signature of a callable returns. */
  returnTypes(symbol, node) {
    return this.checker
      .getTypeOfSymbolAtLocation(symbol, node)
      .getCallSignatures()
      .map((s) => s.getReturnType())
  }

  /** A callable's signatures: one is written inline, several as overloads. */
  callable(symbol, node, self) {
    const checker = this.checker
    const signatures = checker
      .getTypeOfSymbolAtLocation(symbol, node)
      .getCallSignatures()
      .map((s) => ({
        ...withDoc(ts.displayPartsToString(s.getDocumentationComment(checker)).trim()),
        ...this.typeParamsOf(s.getDeclaration()?.typeParameters),
        params: s.getParameters().map((p) => this.paramOf(p, node)),
        returns: this.returnOf(s.getReturnType(), node, self),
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

/** A step's kind: a shared step's, or what its body adds; none where the body says neither. */
function kindOf(name, body) {
  if (Object.hasOwn(SHARED_KINDS, name)) return SHARED_KINDS[name]
  const adds = new Set(
    callsUnder(body)
      .map((c) => c.expression)
      .filter((e) => ts.isPropertyAccessExpression(e))
      .filter((e) => e.expression.kind === ts.SyntaxKind.ThisKeyword)
      .filter((e) => Object.hasOwn(ADDS, e.name.text))
      .map((e) => ADDS[e.name.text]),
  )
  return adds.size > 1 ? 'dual' : [...adds][0]
}

function describeClass(p, symbol, decl) {
  const checker = p.checker
  const methods = []
  let hidden = 0
  for (const member of decl.members) {
    if (!ts.isMethodDeclaration(member) || member.body === undefined) continue
    if (isHidden(member)) {
      hidden++
      continue
    }
    const method = checker.getSymbolAtLocation(member.name)
    const name = method.getName()
    const c = p.callable(method, member, true)
    const returnsStep = p
      .returnTypes(method, member)
      .every((t) => t.isThisType === true || p.isStepInstance(t))
    const role = p.terminals.has(name) ? 'terminal' : returnsStep ? 'step' : 'query'
    const kind = role === 'step' ? kindOf(name, member.body) : undefined
    methods.push({
      name,
      ...withDoc(c.doc),
      role,
      ...(kind ? { kind } : {}),
      ...without(c, 'doc'),
    })
  }
  const bases = (decl.heritageClauses ?? [])
    .filter((h) => h.token === ts.SyntaxKind.ExtendsKeyword)
    .flatMap((h) => h.types)
    .map((t) =>
      p.classRef(
        resolved(checker, checker.getSymbolAtLocation(t.expression)),
        (t.typeArguments ?? []).map((a) => ({
          ts: text(checker, checker.getTypeAtLocation(a), a),
        })),
      ),
    )
  return {
    name: symbol.getName(),
    ...withDoc(doc(checker, symbol)),
    file: relative(ROOT, decl.getSourceFile().fileName),
    ...p.typeParamsOf(decl.typeParameters),
    ...(bases.length ? { extends: bases } : {}),
    methods,
    ...(hidden ? { hiddenMethods: hidden } : {}),
  }
}

/** Every class that extends a step class and is not declared one: its own methods write no step. */
function refuseUnrecordedClasses(p) {
  for (const file of p.files) {
    const walk = (n) => {
      if (ts.isClassDeclaration(n) && n.name) {
        const s = p.checker.getSymbolAtLocation(n.name)
        const methods = n.members.filter((m) => ts.isMethodDeclaration(m) && m.body && !isHidden(m))
        if (
          methods.length &&
          !p.stepClasses.has(s) &&
          p.isStepInstance(p.checker.getTypeAtLocation(n))
        )
          p.refuse(
            n,
            `${n.name.text} extends a step class and is not declared one: write nativeSteps(${n.name.text}) after it`,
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

/** Every value a package's entry points export, `{ name, symbol, decl, entryPoints }`, each once. */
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
      if (!(symbol.flags & (ts.SymbolFlags.Function | ts.SymbolFlags.Variable))) continue
      const name = exported.getName()
      const decl =
        symbol.declarations?.find((d) => ts.isFunctionDeclaration(d) && d.body) ??
        symbol.declarations?.find((d) => ts.isVariableDeclaration(d))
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
  return returns.length > 0 && returns.every((t) => t.flags & PRIMITIVE) ? 'query' : 'value'
}

/** Each export of a package and what it is to a rule, before any is described. */
function readExports(p) {
  return exportsOf(p).map((e) => {
    const origin = reExportedFrom(p, e.decl)
    if (origin) return { ...e, origin }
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
    else if (!e.role) unrecorded.push(e.name)
    else functions.push(describeFunction(p, e))
  }
  functions.sort((a, b) => byText(a.name, b.name) || byText(a.file, b.file))
  reExports.sort((a, b) => byText(a.name, b.name))
  return { functions, reExports, unrecorded: [...new Set(unrecorded)].sort(byText) }
}

function describeFunction(
  p,
  { name, symbol, decl, entryPoints: from, site, own, constant, members, role },
) {
  const c = p.callable(symbol, decl, false)
  return {
    name,
    ...withDoc(c.doc),
    role,
    ...(constant ? { constant: true } : {}),
    file: relative(ROOT, decl.getSourceFile().fileName),
    entryPoints: from,
    ...(site ? { plan: { name: site.name, ...(site.from ? { from: site.from } : {}) } } : {}),
    ...without(c, 'doc'),
    ...(constant ? { params: [], returns: p.returnOf(own, decl, false) } : {}),
    ...(members ? { members: members.map((m) => describeMember(p, m, decl)) } : {}),
  }
}

/** A method of an object that starts a rule and is no class (`smells.duplicateBodies(p)`). */
function describeMember(p, member, node) {
  const c = p.callable(member, node, false)
  return { name: member.getName(), ...withDoc(c.doc), role: 'step', ...without(c, 'doc') }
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
      `${at(call)}: what is recorded here has no name that can be read: give it a literal`,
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
    refuseUnrecordedClasses(p)
    const exported = readExports(p)
    for (const s of typesMade(p, exported)) shared.made.add(s)
    return [p, exported]
  })
  const descriptions = packages.map(([p, exported]) => {
    const { pkg, dialect } = p
    const own = [...classes.found].filter(([, c]) => c.pkg === pkg)
    const described = own.map(([symbol, c]) => describeClass(p, symbol, c.decl))
    const { functions, reExports, unrecorded } = describeFunctions(p, exported)
    refuseUnattached(p, functions)
    return {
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
  })
  return { descriptions, refusals }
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
