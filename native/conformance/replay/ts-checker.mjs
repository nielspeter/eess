// TypeScript's checker for the command line (`eess-ts-native check`, `EESS_TS_CHECKER`) and the
// conformance runners: the host's half of the type reads a rule or a recipe makes (findings 4680,
// 4682), answered with ts-morph's own `Type` and `Symbol`, as eess-ts reads them, over stock's
// ts-morph project of the tsconfig a request names (`new Project({ tsConfigFilePath })`, and
// `workspace()`'s). The engine judges with the facts; nothing here decides a verdict. One JSON
// request a line on stdin, one JSON answer a line on stdout (`crates/eess-ts-native/src/check/checker.rs`).
//
//   EESS_TS_CHECKER="node native/conformance/replay/ts-checker.mjs" eess-ts-native check <plan>
//   node native/conformance/replay/ts-checker.mjs --held <file>
//
// `--held`: a JSON list of projects built by hand and held in memory, each as its host sends it
// (`{"tsConfigPath", "options", "files": [{"path", "text"}], "also"}`, `held.rs`): a request naming
// one's `tsConfigPath` is answered over a ts-morph project in memory holding those texts, with
// those options, as the caller's own was (`tests/conformance.rs`, finding 5801).
//
// ts-morph is the one of the eess tree's eess-ts (EESS_ROOT, else `eess-main/`), the version the
// recorded answers were made with. Each element is handed by its span (`{"file", "at": {"start",
// "end", "kinds"}}`, UTF-16 units): the innermost node of one of those kinds with that span (any
// kind but a syntax list for none). A function of a rule is `"fn": {"body", "kinds"}` beside it,
// as the host finds its function-like node; one an elements call's caller gave is `"given":
// "function"` (`tests/element_cases.rs`, finding 5806). Reads: `classes()`' and `types()`'
// (`typeProperties`, `propertyType`, `classParameters`, `heritage`), `noAnyProperties()`'
// (`properties`), and a function's (`return`, `parameters`, `returnShape`); a class's and a function's
// parameters and a class's properties are those the engine sent the spans of (`params`, `props`,
// finding 5983), each typed. Another is declined by name.
import { createInterface } from 'node:readline'
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { resolve, join } from 'node:path'
import { EESS_ROOT } from '../eess-root.mjs'

const require = createRequire(join(EESS_ROOT, 'packages', 'ts', 'package.json'))
const { Project, Node, SyntaxKind } = require('ts-morph')

const projects = new Map()
// The projects held in memory (`--held <file>`), by their tsconfig path.
const heldAt = process.argv.indexOf('--held')
const held = new Map(heldAt < 0 ? [] : JSON.parse(readFileSync(process.argv[heldAt + 1], 'utf8')).map((h) => [h.tsConfigPath, h]))
/** A project held in memory, as the caller's was: its texts, with the options its host sent. */
function heldProject(sent) {
  const p = new Project({ useInMemoryFileSystem: true, compilerOptions: sent.options ?? {} })
  for (const f of [...(sent.files ?? []), ...(sent.also ?? [])]) p.createSourceFile(f.path, f.text, { overwrite: true })
  return p
}
/** The ts-morph project eess-ts's `project()` or `workspace()` builds for the request's project. */
function projectOf(named) {
  const tsconfigs = typeof named?.tsconfig === 'string' ? [named.tsconfig] : Array.isArray(named?.tsconfigs) ? named.tsconfigs : undefined
  if (tsconfigs === undefined || tsconfigs.length === 0) throw new Declined(`a request whose project is not a tsconfig: ${JSON.stringify(named)}`)
  if (tsconfigs.length === 1 && held.has(tsconfigs[0])) {
    let p = projects.get(`held\0${tsconfigs[0]}`)
    if (p === undefined) projects.set(`held\0${tsconfigs[0]}`, (p = heldProject(held.get(tsconfigs[0]))))
    return p
  }
  // `workspace()`: its tsconfigs resolved and sorted, the first one's options, every one's files.
  const sorted = tsconfigs.map((p) => resolve(p)).sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))
  const key = sorted.join('\0')
  let p = projects.get(key)
  if (p === undefined) {
    p = new Project({ tsConfigFilePath: sorted[0] })
    for (const more of sorted.slice(1)) p.addSourceFilesFromTsConfig(more)
    projects.set(key, p)
  }
  return p
}

class Declined extends Error {}

/**
 * The innermost node of `file` with `getStart()` `at.start`, `getEnd()` `at.end` and a kind among
 * `at.kinds` (any kind but a syntax list for none), as the host's checker finds an element handed by
 * its span (`native-checker.ts`' `nodeAt`).
 */
function nodeAt(project, file, at) {
  const sf = project.getSourceFile(file)
  if (sf === undefined) throw new Declined(`${file} is not in the checker's program`)
  if (at === null || typeof at !== 'object' || !Array.isArray(at.kinds)) throw new Declined(`an element of ${file} named by no span`)
  const csf = sf.compilerNode
  const kinds = new Set(at.kinds.map((k) => SyntaxKind[k]))
  const wanted = kinds.size === 0 ? (n) => n.kind !== SyntaxKind.SyntaxList : (n) => kinds.has(n.kind)
  let found
  const visit = (n) => {
    if (n.end === at.end && n.getStart(csf) === at.start && wanted(n)) found = n
    for (const c of n.getChildren(csf)) if (c.pos <= at.start && at.end <= c.end) visit(c)
  }
  visit(csf)
  if (found === undefined) throw new Declined(`no ${at.kinds.join(' or ') || 'node'} at ${file}:${at.start}-${at.end} in the checker's program`)
  return sf._getNodeFromCompilerNode(found)
}

/**
 * A function's function-like node (`{"at", "fn": {"body", "kinds"}}`, finding 4931): the nearest
 * ancestor of a kind among `fn.kinds` of the node spanning its body, or, with no body, the node
 * itself where its kind is among them, as the host finds it (`native-types.ts`' `functionLikeAt`).
 */
function functionAt(project, element) {
  const node = nodeAt(project, element.file, element.at)
  // An `ArchFunction` a caller gave (an elements call, `"given": "function"`): its node's own reads
  // (`fromFunctionDeclaration`, `fromMethodDeclaration`, …), where its node is the function.
  if (element.fn === undefined) {
    if (element.given === 'function' && typeof node.getReturnType === 'function' && typeof node.getParameters === 'function') return node
    throw new Declined(`a function read of a ${node.getKindName()} given as ${String(element.given)}, which this checker does not read`)
  }
  const like = Array.isArray(element.fn?.kinds) ? element.fn.kinds : []
  if (element.fn?.body == null) {
    if (like.includes(node.getKindName())) return node
  } else {
    for (let up = nodeAt(project, element.file, element.fn.body).getParent(); up !== undefined; up = up.getParent()) if (like.includes(up.getKindName())) return up
  }
  throw new Declined(`no function-like node of ${element.name ?? '<anonymous>'} (${element.file}) in the checker's program`)
}

/** What eess-ts's type matchers read of a type (`native-types.ts`' `factsOf`). */
function factsOf(type, depth) {
  const t = type.getNonNullableType()
  const members = t.isUnion() ? t.getUnionTypes() : undefined
  const element = depth > 0 && t.isArray() ? t.getArrayElementType() : undefined
  return {
    text: type.getText(),
    nonNullable: {
      text: t.getText(),
      string: t.isString(),
      number: t.isNumber(),
      boolean: t.isBoolean(),
      array: t.isArray(),
      union: members === undefined ? null : { members: members.length, literals: members.filter((m) => m.isStringLiteral() || m.isNumberLiteral()).length },
      stringLiteral: t.isStringLiteral() ? String(t.getLiteralValue()) : null,
      element: element === undefined ? null : factsOf(element, depth - 1),
    },
  }
}

/** eess-ts's `isPropertyReadonly` (`conditions/members.ts`). */
function isPropertyReadonly(prop) {
  for (const d of prop.getDeclarations()) {
    if ((Node.isPropertySignature(d) || Node.isPropertyDeclaration(d)) && d.isReadonly()) return true
  }
  const links = prop.compilerSymbol.links
  return typeof links === 'object' && links !== null && typeof links.checkFlags === 'number' && (links.checkFlags & 8) !== 0
}

/** A heritage clause as `extendType` reads it. */
const clause = (ext) => ({ text: ext.getText(), resolved: ext.getType().getSymbol()?.getName() ?? null })

/** Every clause `clausesReach` (`helpers/heritage.ts`) walks from `clauses`, `seen` shared. */
function reached(clauses, seen, out) {
  for (const ext of clauses) {
    out.push(clause(ext))
    for (const d of ext.getType().getSymbol()?.getDeclarations() ?? []) {
      if (!Node.isInterfaceDeclaration(d) || seen.has(d)) continue
      seen.add(d)
      reached(d.getExtends(), seen, out)
    }
  }
  return out
}

/** The type references of an alias's intersection, as `intersectionNames` reads them. */
function intersection(node, out) {
  if (node === undefined) return out
  if (Node.isParenthesizedTypeNode(node)) return intersection(node.getTypeNode(), out)
  if (!Node.isIntersectionTypeNode(node)) return out
  for (const member of node.getTypeNodes()) {
    if (Node.isParenthesizedTypeNode(member)) {
      intersection(member, out)
      continue
    }
    if (!Node.isTypeReference(member)) continue
    const symbol = member.getType().getSymbol()
    const clauses = (symbol?.getDeclarations() ?? []).filter((d) => Node.isInterfaceDeclaration(d)).flatMap((d) => reached(d.getExtends(), new Set([d]), []))
    out.push({ name: member.getTypeName().getText(), symbol: symbol?.getName() ?? null, clauses })
  }
  return out
}

function answerOf(read, node) {
  switch (read.of) {
    case 'typeProperties':
      return node.getType().getProperties().map((p) => ({ name: p.getName(), readonly: isPropertyReadonly(p) }))
    case 'propertyType': {
      const prop = node.getType().getProperty(read.property)
      return prop === undefined ? null : factsOf(prop.getTypeAtLocation(node), read.depth ?? 0)
    }
    case 'heritage':
      if (Node.isInterfaceDeclaration(node)) return { clauses: reached(node.getExtends(), new Set([node]), []) }
      if (Node.isTypeAliasDeclaration(node)) return { text: node.getType().getText(), intersection: intersection(node.getTypeNode(), []) }
      throw new Declined('a heritage read of an element that is neither an interface nor a type alias')
    default:
      throw new Declined(`the command line's checker does not answer the type read \`${String(read.of)}\``)
  }
}

/** The reads of a function (`functions()`, `resolvers()`; finding 4680), as eess-ts's conditions read its `ArchFunction`. */
const FUNCTION_READS = new Set(['return', 'parameters', 'returnShape'])

/** `followPattern`'s read of a return type (`conditions/pattern.ts`): `Promise<T>` read as `T`; each property's type at the type's first declaration, else the property's. */
function shapeOf(returned, properties, depth) {
  let type = returned
  if (type.getText().startsWith('Promise<')) {
    const args = type.getTypeArguments()
    if (args.length === 1 && args[0] !== undefined) type = args[0]
  }
  return properties.map((name) => {
    const prop = type.getProperty(name)
    if (prop === undefined) return { missing: true }
    const typeDeclarations = type.getSymbol()?.getDeclarations()
    const propDeclarations = prop.getDeclarations()
    const declaration = (typeDeclarations !== undefined && typeDeclarations.length > 0 ? typeDeclarations[0] : undefined) ?? (propDeclarations.length > 0 ? propDeclarations[0] : undefined)
    if (declaration === undefined) return { undeclared: true }
    return { type: factsOf(prop.getTypeAtLocation(declaration), depth) }
  })
}

function functionAnswerOf(read, fn) {
  const depth = read.depth ?? 0
  switch (read.of) {
    case 'return':
      return factsOf(fn.getReturnType(), depth)
    // A function an elements call's caller gave, whose parameters the engine does not name.
    case 'parameters':
      return fn.getParameters().map((p) => ({ name: p.getName(), type: factsOf(p.getType(), depth) }))
    default:
      return shapeOf(fn.getReturnType(), Array.isArray(read.properties) ? read.properties : [], depth)
  }
}

/**
 * The type at each span the engine sent (`[start, end]`) of a node of `kind`: the parameters a
 * class's or a function's (`params`, findings 5956's E16, 5983) or the property declarations of a
 * class (`props`, `noAnyProperties()`) it chose and named.
 */
function typesAt(project, e, spans, kind) {
  if (!Array.isArray(spans)) throw new Declined(`a type read of ${String(e.file)} the engine sent no spans for`)
  return spans.map(([start, end]) => nodeAt(project, e.file, { start, end, kinds: [kind] }).getType())
}

/**
 * A read the engine names by spans: a class's or a function's parameters, a class's properties. A
 * rule's element carries its own (`e.params`, `e.props`); an elements call sends them beside the
 * elements, one list each (`request.params[k]`, `request.props[k]`).
 */
function sentSpans(read, e, request, k) {
  const key = read.of === 'properties' ? 'props' : 'params'
  return e[key] ?? (Array.isArray(request[key]) ? request[key][k] : undefined)
}
function typedBySpans(project, read, e, spans) {
  if (read.of === 'properties') return typesAt(project, e, spans, 'PropertyDeclaration').map((t) => t.getText())
  return typesAt(project, e, spans, 'Parameter').map((t) => factsOf(t, read.depth ?? 0))
}
/** The reads named by spans; a function's `parameters` only where the engine sent them. */
const BY_SPANS = new Set(['classParameters', 'parameters', 'properties'])
const bySpans = (read, spans) => BY_SPANS.has(read.of) && (read.of !== 'parameters' || spans !== undefined)

function answer(request) {
  try {
    if (request.call !== 'typeReads') throw new Declined(`the command line's checker answers type reads, not \`${String(request.call)}\``)
    const project = projectOf(request.project)
    const read = request.read ?? {}
    const results = (request.elements ?? []).map((e, k) => {
      const spans = sentSpans(read, e, request, k)
      if (bySpans(read, spans)) return typedBySpans(project, read, e, spans)
      return FUNCTION_READS.has(read.of) ? functionAnswerOf(read, functionAt(project, e)) : answerOf(read, nodeAt(project, e.file, e.at))
    })
    return { results }
  } catch (error) {
    if (error instanceof Declined) return { declined: error.message }
    return { threw: String(error?.stack ?? error) }
  }
}

const lines = createInterface({ input: process.stdin, crlfDelay: Infinity })
for await (const line of lines) {
  if (line.trim() === '') continue
  let request
  try {
    request = JSON.parse(line)
  } catch (error) {
    process.stdout.write(JSON.stringify({ threw: `a request that is not JSON: ${String(error)}` }) + '\n')
    continue
  }
  process.stdout.write(JSON.stringify(answer(request)) + '\n')
}
