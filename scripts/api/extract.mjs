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
 * Each callable has its parameters (TypeScript's text of each type, optional, rest, default), what it
 * returns, its type parameters, overloads and doc comment. The type vocabulary beside `ts` is tasks 77
 * and 78's.
 *
 * **What it cannot read it refuses**, and never leaves out: an entry point with no source, a class that
 * extends a step class and records no step, a recorded name that is no literal, a recorded name no
 * described callable carries. The gate fails on a refusal, and nothing is written.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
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
    this.files = shared.sources.filter((f) =>
      f.fileName.startsWith(join(ROOT, 'packages', pkg, 'src/')),
    )
  }

  /** A class reference: which description holds it. */
  classRef(symbol, typeArgs = []) {
    const known = this.stepClasses.get(symbol)
    const decl = symbol.declarations?.[0]
    const pkg = known?.pkg ?? (decl && moduleKey(decl.getSourceFile().fileName)?.split(':')[0])
    return {
      name: symbol.getName(),
      ...(pkg && pkg !== this.pkg ? { dialect: DIALECT_OF.get(pkg) } : {}),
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

  /** A type as the description writes it: TypeScript's text, and the class or option shape it names. */
  typeOf(type, node, self) {
    const out = { ts: text(this.checker, type, node) }
    if (self && (type.isThisType === true || out.ts === 'this')) return { ...out, self: true }
    const cls = this.stepClassOf(type)
    if (cls) {
      const args = type.aliasTypeArguments ?? this.checker.getTypeArguments(parts(type)[0])
      out.class = this.classRef(
        cls,
        args.map((a) => ({ ts: text(this.checker, a, node) })),
      )
    }
    const shape = this.shapeOf(type, node)
    return shape ? { ...out, options: shape } : out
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
   * The option shape a type names, recorded once: a named object type of data, from an eess package. A
   * key that is a symbol is a brand eess's own function puts on what it makes, never an option.
   */
  shapeOf(type, node) {
    const checker = this.checker
    const [t, more] = parts(type)
    if (!t || more) return undefined
    const named = t.aliasSymbol ?? t.getSymbol()
    const decl = named?.declarations?.[0]
    if (
      !decl ||
      !(ts.isInterfaceDeclaration(decl) || ts.isTypeAliasDeclaration(decl)) ||
      !moduleKey(decl.getSourceFile().fileName) ||
      !(t.flags & ts.TypeFlags.Object) ||
      t.getCallSignatures().length > 0
    )
      return undefined
    const all = checker.getPropertiesOfType(t)
    const isFunction = (p) =>
      parts(checker.getTypeOfSymbolAtLocation(p, node)).some((x) => x.getCallSignatures().length)
    if (all.length === 0 || all.some(isFunction)) return undefined
    const name = named.getName()
    const file = relative(ROOT, decl.getSourceFile().fileName)
    const before = this.shapes.get(name)
    if (before && before.file !== file)
      this.refuse(node, `two option shapes are named ${name}: ${before.file} and ${file}`)
    if (!before)
      this.shapes.set(name, {
        name,
        ...withDoc(doc(checker, named)),
        file,
        ...this.typeParamsOf(decl.typeParameters),
        fields: all
          .filter((f) => !f.escapedName.startsWith('__@'))
          .map((f) => ({
            name: f.getName(),
            ...withDoc(doc(checker, f)),
            type: { ts: text(checker, checker.getTypeOfSymbolAtLocation(f, node), node) },
            ...(f.flags & ts.SymbolFlags.Optional ? { optional: true } : {}),
          })),
      })
    return name
  }

  refuse(node, why) {
    this.refusals.push(`${at(node)}: ${why}`)
  }

  /** A parameter's name as an author reads it: a leading `_` says only that the body does not read it. */
  paramsOf(signature, node) {
    return signature.getParameters().map((p) => {
      const decl = p.valueDeclaration
      const param = decl && ts.isParameter(decl) ? decl : undefined
      return {
        name: p.getName().replace(/^_(?=[a-z])/, ''),
        type: this.typeOf(this.checker.getTypeOfSymbolAtLocation(p, node), node, false),
        ...(param && (param.questionToken || param.initializer) ? { optional: true } : {}),
        ...(param?.dotDotDotToken ? { rest: true } : {}),
        ...(param?.initializer ? { default: param.initializer.getText() } : {}),
      }
    })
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
        params: this.paramsOf(s, node),
        returns: this.typeOf(s.getReturnType(), node, self),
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
    if (props.length === 0 || !props.every(starts)) return undefined
    return props.map((p) => {
      const c = this.callable(p, node, false)
      return { name: p.getName(), ...withDoc(c.doc), role: 'step', ...without(c, 'doc') }
    })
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

function describeFunctions(p) {
  const functions = []
  const unrecorded = []
  const reExports = []
  for (const { name, symbol, decl, entryPoints: from } of exportsOf(p)) {
    // Another package's, re-exported (eess-md's `not`, `and`, `or`, `correspondence`, plan 0089): its
    // own description holds it.
    const origin = reExportedFrom(p, decl)
    if (origin) {
      reExports.push({ name, dialect: origin })
      continue
    }
    const site = siteOf(p, name, decl)
    const own = p.checker.getTypeOfSymbolAtLocation(symbol, decl)
    const returns = p.returnTypes(symbol, decl)
    const constant = returns.length === 0
    const members = p.membersOf(
      constant ? own : returns.length === 1 ? returns[0] : undefined,
      decl,
    )
    const role = roleOf(p, site, returns, members)
    if (!role) {
      unrecorded.push(name)
      continue
    }
    const c = p.callable(symbol, decl, false)
    functions.push({
      name,
      ...withDoc(c.doc),
      role,
      ...(constant ? { constant: true } : {}),
      file: relative(ROOT, decl.getSourceFile().fileName),
      entryPoints: from,
      ...(site ? { plan: { name: site.name, ...(site.from ? { from: site.from } : {}) } } : {}),
      ...without(c, 'doc'),
      ...(constant ? { params: [], returns: p.typeOf(own, decl, false) } : {}),
      ...(members ? { members } : {}),
    })
  }
  functions.sort((a, b) => byText(a.name, b.name) || byText(a.file, b.file))
  reExports.sort((a, b) => byText(a.name, b.name))
  return { functions, reExports, unrecorded: [...new Set(unrecorded)].sort(byText) }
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
  }
  const descriptions = PACKAGES.map(([pkg, dialect]) => {
    const p = new Package(shared, pkg, dialect)
    p.sites = recorded.sites.filter((s) => p.files.includes(s.call.getSourceFile()))
    refuseUnrecordedClasses(p)
    const own = [...classes.found].filter(([, c]) => c.pkg === pkg)
    const described = own.map(([symbol, c]) => describeClass(p, symbol, c.decl))
    const { functions, reExports, unrecorded } = describeFunctions(p)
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
