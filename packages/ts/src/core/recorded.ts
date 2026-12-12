/**
 * What eess-ts's predicate, condition and matcher functions hand back (ADR-025 clauses 2 and 4,
 * finding 5201): a token the kernel's recorder names by the call that made it (the function's name
 * and arguments, from the entry point it is exported from), which the engine reads in the rule's
 * plan. A token judges nothing in JavaScript. Called by the caller itself on elements it holds
 * (`predicate.test(element)`, `condition.evaluate(elements, context)`, `matcher.matches(node)`),
 * it is judged by the engine on those elements (finding 5204); what the engine cannot identify or
 * read is refused by name (clause 5).
 */
import type { ArchViolation, Condition, ConditionContext, Predicate } from '@nielspeter/eess'
import {
  nativeDecline,
  nativeRecipes,
  nativeChainToPlan,
  nativeAskRead,
  nativeDataCopy,
  isRecord,
  writeStderr,
} from '@nielspeter/eess/internal'
import type { DeclaredGlobs } from '@nielspeter/eess'
import type { NativePlanContext, NativeStep } from '@nielspeter/eess/internal'
import type { SyntaxKind } from 'ts-morph'
import { loadedTsMorph } from '../ts-morph-lazy.js'
import { dirname } from 'node:path'
import type { TypeMatcher } from './type-matcher.js'
import { factsOf, type TypeLike } from '../native-types.js'
import { ELEMENT_READS, elementRead, propertyTypes } from '../native-element-reads.js'
import { workspaceTsconfigsOf } from './project.js'
import { heldIdOf, heldRefOf, projectViewTsconfigs, viewElementOf } from '../native-view.js'
import { handedElements, nativeAskTs } from '../native-collect.js'
import { broadWarned, markEmptyByEngine } from './engine-marks.js'
import type { PairCondition } from './pair-condition.js'
import type { LayerPair } from '../models/cross-layer.js'

/** What `String` writes of an answer's member, `''` where it has none (`String(v ?? '')`). */
function textOf(v: unknown): string {
  const text: unknown = v ?? ''
  return String(text)
}

const DIALECT = 'eess-ts'

/**
 * A token records the call that made it as the package's entry records it (`name` the entry's
 * name, `from` the entry), so a token eess makes inside its own code (a preset's) has the recipe a
 * caller's has (finding 5206); one the recorder recorded keeps the recorder's.
 */
export function recordedAs<T extends object>(
  token: T,
  name: string,
  from: string | undefined,
  args: ArrayLike<unknown> | undefined,
): T {
  if (from !== undefined && args !== undefined && !nativeRecipes.has(token))
    nativeRecipes.set(token, [{ name, from, args: Array.from(args) }])
  return token
}

/** Refused by name: `name()` asked what the engine cannot answer here. */
function refused(name: string, why: string): never {
  return nativeDecline(DIALECT, `${name}()`, 'rule-kind-not-ported', why)
}

/** A member of `o` called, if it is a function; `undefined` otherwise or when it throws. */
function asked(o: object, method: string): unknown {
  const f: unknown = Reflect.get(o, method)
  if (typeof f !== 'function') return undefined
  try {
    const out: unknown = Reflect.apply(f, o, [])
    return out
  } catch (error) {
    void error // deliberate: a member a node does not answer is a field it lacks
    return undefined
  }
}

/** A ts-morph node (it has a kind name and a compiler node). */
function isNode(v: unknown): v is object {
  return (
    typeof v === 'object' &&
    v !== null &&
    typeof Reflect.get(v, 'getKindName') === 'function' &&
    'compilerNode' in v
  )
}

/**
 * A ts-morph node as the engine identifies it: its file, kind, span (UTF-16, no trivia), line and
 * name; a native view's read off the view, asking nothing it refuses (finding 5530).
 */
function nodeOf(n: object): Record<string, unknown> {
  const viewed = viewElementOf(n)
  if (viewed !== undefined) return viewed.node
  const sf = asked(n, 'getSourceFile')
  const name = asked(n, 'getName')
  return {
    kind: asked(n, 'getKindName'),
    file: isNode(sf) ? asked(sf, 'getFilePath') : undefined,
    pos: asked(n, 'getPos'),
    start: asked(n, 'getStart'),
    end: asked(n, 'getEnd'),
    line: asked(n, 'getStartLineNumber'),
    ...(typeof name === 'string' ? { name } : {}),
  }
}

/** The ts-morph project a node lives in; a native view's, the project its handle names (finding 5530). */
function projectOf(n: object): object | undefined {
  const viewed = viewElementOf(n)
  if (viewed !== undefined) return viewed.project
  const sf = asked(n, 'getSourceFile')
  const project = isNode(sf) ? asked(sf, 'getProject') : undefined
  return typeof project === 'object' && project !== null ? project : undefined
}

/** The tsconfig of a ts-morph project on the disk, which the engine reads; none for one in memory. */
function tsconfigOf(project: object | undefined): string | undefined {
  if (project === undefined) return undefined
  // A native view's project: the tsconfig the engine read it from, asked of nothing (finding 5530).
  const viewed = projectViewTsconfigs(project)
  if (viewed !== undefined) return viewed.tsconfigs[0]
  const fs = asked(project, 'getFileSystem')
  if (typeof fs === 'object' && fs !== null && fs.constructor.name === 'InMemoryFileSystemHost')
    return undefined
  const options = asked(project, 'getCompilerOptions')
  const path = isRecord(options) ? options['configFilePath'] : undefined
  return typeof path === 'string' ? path : undefined
}

/**
 * A project the caller built by hand, as the engine reads one from texts: its files and options.
 * `onDisk`: a project of tsconfigs on the disk whose files the caller changed in memory (finding
 * 5252): read from its texts over the disk beneath them, each tsconfig's folder a root.
 */
function heldOf(project: object, onDisk?: readonly string[]): Record<string, unknown> {
  const files = asked(project, 'getSourceFiles')
  const options = asked(project, 'getCompilerOptions')
  return {
    files: (Array.isArray(files) ? files : [])
      .filter(isNode)
      .map((f) => ({ path: asked(f, 'getFilePath'), text: asked(f, 'getFullText') })),
    also: [],
    options: isRecord(options) ? nativeDataCopy(options) : {},
    tsConfigPath: onDisk?.[0] ?? null,
    disk: onDisk !== undefined,
    ...(onDisk === undefined ? {} : { roots: onDisk.map((t) => dirname(t)) }),
  }
}

/** Whether the caller changed a file of `project` in memory: one ts-morph has not saved (`isSaved()`). */
function changedInMemory(project: object): boolean {
  // A native view's project is the engine's read of the disk: no file of it is changed in memory (finding 5530).
  if (projectViewTsconfigs(project) !== undefined) return false
  const files = asked(project, 'getSourceFiles')
  return (Array.isArray(files) ? files : []).some((f) => isNode(f) && asked(f, 'isSaved') === false)
}

/** One element the caller holds as the engine reads it (an eess-ts model or a ts-morph node), and its tsconfig. */
function elementOf(
  name: string,
  el: unknown,
): { element: Record<string, unknown>; project: object | undefined } {
  if (isNode(el)) return { element: { node: nodeOf(el) }, project: projectOf(el) }
  if (typeof el === 'object' && el !== null && typeof Reflect.get(el, 'getNode') === 'function') {
    const node = asked(el, 'getNode')
    if (!isNode(node)) return refused(name, 'an element whose node is not a ts-morph node')
    // A member the element has (`in`): a native view answers every other member with a refusal.
    const has = (m: string): boolean => m in el && typeof Reflect.get(el, m) === 'function'
    const wrapper = has('getMethodName')
      ? 'call'
      : has('getAttributeNames')
        ? 'jsx'
        : has('getParameters')
          ? 'function'
          : undefined
    if (wrapper === undefined)
      return refused(name, 'an element with a node that is no eess-ts model')
    const elementName = asked(el, 'getName')
    return {
      element: {
        wrapper,
        ...(typeof elementName === 'string' ? { name: elementName } : {}),
        line: asked(el, 'getStartLineNumber') ?? null,
        node: nodeOf(node),
      },
      project: projectOf(node),
    }
  }
  const duck = duckOf(name, el)
  if (duck !== undefined) return duck
  return refused(name, 'an element that is not a node of a ts-morph project')
}

/** The identity predicates and the one member of the element each reads (`Named`, `Exportable`, `Located`). */
const READS: Readonly<Record<string, 'getName' | 'isExported' | 'getSourceFile'>> = {
  haveNameMatching: 'getName',
  haveNameStartingWith: 'getName',
  haveNameEndingWith: 'getName',
  areExported: 'isExported',
  areNotExported: 'isExported',
  resideInFile: 'getSourceFile',
  resideInFolder: 'getSourceFile',
}

/**
 * An element the caller made of the one member an identity predicate reads (finding 5206): its name
 * (`getName()`) or whether it is exported (`isExported()`), sent as data; a `Located`'s source file
 * (`getSourceFile()`), sent as that file's node in its project. `undefined` for any other.
 */
function duckOf(
  name: string,
  el: unknown,
): { element: Record<string, unknown>; project: object | undefined } | undefined {
  const reads = READS[name]
  if (reads === undefined || typeof el !== 'object' || el === null) return undefined
  const member: unknown = Reflect.get(el, reads)
  if (typeof member !== 'function') return undefined
  // Called as eess-ts's predicate calls it: what it throws, the caller's own error, passes.
  const read: unknown = Reflect.apply(member, el, [])
  if (reads === 'getName')
    return {
      element: { identity: { name: typeof read === 'string' ? read : null } },
      project: undefined,
    }
  if (reads === 'isExported')
    return { element: { identity: { exported: Boolean(read) } }, project: undefined }
  if (!isNode(read))
    return refused(name, 'an element whose getSourceFile() is not a ts-morph source file')
  return { element: { node: nodeOf(read) }, project: projectOf(read) }
}

/** The plan of `name()`'s recipe; one that holds a value that is not data is declined by name. */
function planOf(name: string, recipe: readonly NativeStep[]): { chain: unknown[] } {
  const ctx: NativePlanContext = { opaque: [], unrecorded: [] }
  const plan = { chain: nativeChainToPlan(recipe, ctx) }
  if (ctx.opaque.length > 0)
    return nativeDecline(
      DIALECT,
      `${name}()`,
      'value-not-data',
      ctx.opaque[0] ?? 'a value that is not data',
    )
  return plan
}

/** One call the caller made of `token`, judged by the engine on the elements it gave. */
function judgedOn(
  name: string,
  token: object,
  method: 'test' | 'evaluate' | 'matches' | 'trivia',
  given: readonly unknown[],
  context?: ConditionContext,
): Record<string, unknown> {
  const recipe = nativeRecipes.get(token)
  if (recipe === undefined)
    return refused(
      name,
      `${name}() made where the recorder does not reach, so the engine has no recipe for it`,
    )
  const plan = planOf(name, recipe)
  const described = given.map((el) => elementOf(name, el))
  const projects = [...new Set(described.map((d) => d.project))]
  if (projects.length > 1) return refused(name, 'elements of more than one project')
  const project = projects[0]
  const read = readOf(project)
  const request = {
    op: 'elements',
    method,
    plan,
    elements: described.map((d) => d.element),
    ...(context === undefined ? {} : { context }),
    ...read.fields,
  }
  // The type reads of a predicate or condition over functions, answered by the checker of the
  // caller's own elements (finding 5206).
  if (read.named) return nativeAskTs(`${name}()`, request, (call) => typeReadsOf(call, given))
  return nativeAskRead(DIALECT, `${name}()`, request, (call) => typeReadsOf(call, given))
}

/**
 * Where the engine reads the elements of `project`: the request's fields that name it, and whether
 * they name a project built by hand that a rule named (`named`), asked through `nativeAskTs`.
 */
function readOf(project: object | undefined): { fields: Record<string, unknown>; named: boolean } {
  // A project built by hand that a rule named: named by its number and the version its files and
  // texts are now, those sent once per handle and read once there, not sent and read again with each
  // element (finding 5616); the request holds the project in hand while it is asked (finding 6028).
  const heldRef = project === undefined ? undefined : heldRefOf(project)
  if (heldRef !== undefined) return { fields: { tsconfig: [], held: heldRef }, named: true }
  // A `workspace()`'s elements are read in the workspace, all its tsconfigs (finding 5206).
  const workspace = project === undefined ? undefined : workspaceTsconfigsOf(project)
  const tsconfig = tsconfigOf(project)
  // A project on the disk the caller changed in memory is read from its texts (finding 5252).
  const onDisk =
    workspace !== undefined ? [...workspace] : tsconfig === undefined ? undefined : [tsconfig]
  const held =
    project === undefined
      ? undefined
      : onDisk === undefined
        ? heldOf(project)
        : changedInMemory(project)
          ? heldOf(project, onDisk)
          : undefined
  // Views a rule's call back handed out are of the read that rule judges: judged on it, not read
  // again for each element (finding 5531).
  const viewed =
    held === undefined && project !== undefined && projectViewTsconfigs(project) !== undefined
  return {
    fields: {
      tsconfig: held !== undefined || onDisk === undefined ? [] : onDisk,
      ...(workspace !== undefined && held === undefined ? { workspace: true } : {}),
      ...(held === undefined ? {} : { held }),
      ...(viewed ? { viewed: true } : {}),
    },
    named: false,
  }
}

/**
 * A token's `test` of each element a rule's call back handed the caller's function, asked of the
 * engine at once the first time that function asks the token of one of them (finding 5647): one
 * request per token and call back, not one per element. Only where each element's own request
 * would be judged on a read the engine keeps (a project built by hand a rule named, or a rule's
 * views), so every answer is the one that element's own request gets; the token is pure reading,
 * so asking it of elements the caller does not reach changes nothing. `undefined`, and the element
 * asked on its own as before, for any element the engine did not judge here (or would decline),
 * and for every other call.
 */
function testedEach(name: string, token: object, element: unknown): boolean | undefined {
  const handed = handedElements()
  if (handed === undefined || handed.length < 2) return undefined
  let tokens = answeredEach.get(handed)
  if (tokens === undefined) {
    tokens = new Map()
    answeredEach.set(handed, tokens)
  }
  let table = tokens.get(token)
  if (table === undefined) {
    table = askedEach(name, token, handed)
    tokens.set(token, table)
  }
  const at = table?.index.get(element)
  const value = at === undefined ? undefined : table?.values[at]
  return typeof value === 'boolean' ? value : undefined
}

/** Each call back's elements' answers, by token: `null` where they were not asked at once. */
const answeredEach = new WeakMap<readonly unknown[], Map<object, EachAnswered | null>>()

interface EachAnswered {
  /** Each element's place in `values`. */
  index: ReadonlyMap<unknown, number>
  /** The engine's answer per element: `null` where it did not judge that element here. */
  values: readonly unknown[]
}

/** {@link testedEach}'s one request, or `null` where its elements are not asked at once. */
function askedEach(name: string, token: object, handed: readonly unknown[]): EachAnswered | null {
  const recipe = nativeRecipes.get(token)
  if (recipe === undefined) return null
  const ctx: NativePlanContext = { opaque: [], unrecorded: [] }
  const plan = { chain: nativeChainToPlan(recipe, ctx) }
  if (ctx.opaque.length > 0) return null
  const index = new Map<unknown, number>()
  const elements: Record<string, unknown>[] = []
  let project: object | undefined
  for (const el of handed) {
    // The call back's own elements, ts-morph nodes or the views of them: described as `elementOf`
    // describes them, asking nothing a caller wrote and refusing nothing.
    if (!isNode(el) || index.has(el)) return null
    const own = projectOf(el)
    if (own === undefined || (project !== undefined && own !== project)) return null
    project = own
    index.set(el, elements.length)
    elements.push({ node: nodeOf(el) })
  }
  if (
    project === undefined ||
    (heldIdOf(project) === undefined && projectViewTsconfigs(project) === undefined)
  )
    return null
  const read = readOf(project)
  if (!read.named && read.fields['viewed'] !== true) return null
  // No host: a recipe that reads types is not answered here (the engine says `null`), so no
  // checker is asked of an element the caller did not ask of.
  const request = { op: 'elements', method: 'test', each: true, plan, elements, ...read.fields }
  const line = read.named
    ? nativeAskTs(`${name}()`, request)
    : nativeAskRead(DIALECT, `${name}()`, request)
  const values = line['values']
  return Array.isArray(values) && values.length === elements.length ? { index, values } : null
}

/**
 * `{"call": "typeReads", "read": {"of", "depth"}, "elements": [index…]}` of the elements the caller
 * gave: each function's types as eess-ts's predicates and conditions read them (`getReturnType()`,
 * each of `getParameters()`'s `getType()`), their facts read by TypeScript's checker as a rule's
 * are (`factsOf`). The engine judges with them.
 */
function typeReadsOf(
  call: Record<string, unknown>,
  given: readonly unknown[],
): Record<string, unknown> {
  if (call['call'] !== 'typeReads')
    return { threw: `the engine asked a ${String(call['call'])} of an element call` }
  const read = isRecord(call['read']) ? call['read'] : {}
  const depth = typeof read['depth'] === 'number' ? read['depth'] : 0
  const indices = Array.isArray(call['elements']) ? call['elements'] : []
  const typeOf = (v: unknown): TypeLike | undefined => (isTypeLike(v) ? v : undefined)
  // What the engine chose and named for each element, by spans (finding 5983): a class's
  // parameters (`params`), its property declarations (`props`).
  const sent = (key: string, k: number): unknown => {
    const all = call[key]
    return Array.isArray(all) ? all[k] : undefined
  }
  const results: unknown[] = []
  for (const [k, i] of indices.entries()) {
    const el: unknown = typeof i === 'number' ? given[i] : undefined
    if (typeof el !== 'object' || el === null)
      return { declined: 'a type read of an element the caller did not give' }
    const call0 = (o: object, m: string): unknown => {
      const f: unknown = Reflect.get(o, m)
      if (typeof f !== 'function') return undefined
      const out: unknown = Reflect.apply(f, o, [])
      return out
    }
    if (read['of'] === 'return') {
      const t = typeOf(call0(el, 'getReturnType'))
      if (t === undefined)
        return { declined: 'a function whose getReturnType() is not a TypeScript type' }
      results.push(factsOf(t, depth))
    } else if (read['of'] === 'parameters') {
      const params = call0(el, 'getParameters')
      if (!Array.isArray(params))
        return { declined: 'a function whose getParameters() is not a list' }
      const each: unknown[] = []
      const listed: readonly unknown[] = params
      for (const p of listed) {
        const t = typeof p === 'object' && p !== null ? typeOf(call0(p, 'getType')) : undefined
        const pname = typeof p === 'object' && p !== null ? call0(p, 'getName') : undefined
        if (t === undefined || typeof pname !== 'string')
          return { declined: 'a parameter whose type or name is not read' }
        each.push({ name: pname, type: factsOf(t, depth) })
      }
      results.push(each)
    } else if (ELEMENT_READS.has(String(read['of']))) {
      // A class's or a type's read (finding 4682), of the ts-morph node the caller gave.
      const answer = elementRead(read, el, sent('params', k))
      if (answer === undefined)
        return {
          declined: `a type read \`${String(read['of'])}\` of an element that is not what it reads`,
        }
      results.push(answer)
    } else if (read['of'] === 'properties') {
      // `noAnyProperties()`'s, of each property declaration the engine sent the span of (finding 5983).
      const answer = propertyTypes(el, sent('props', k))
      if (answer === undefined)
        return {
          declined:
            'a properties read of an element that is not a class, or of spans it does not hold',
        }
      results.push(answer)
    } else {
      return { declined: `a type read \`${String(read['of'])}\` of an element the caller gave` }
    }
  }
  return { results }
}

/** What a token says it is, asked of the engine once (finding 5204). */
const said = new WeakMap<object, { description: string; syntaxKinds?: SyntaxKind[] }>()

/**
 * What the engine reads `token` as (`method`: what the token is asked as): its description, and for a
 * matcher the node kinds it answers for. A label, not a verdict: where the engine reads no
 * description for the recipe, the function's name stands (`name()`), which no rule reads.
 */
export function describedAs(
  name: string,
  token: object,
  method: 'test' | 'evaluate' | 'matches',
): { description: string; syntaxKinds?: SyntaxKind[] } {
  const known = said.get(token)
  if (known !== undefined) return known
  const recipe = nativeRecipes.get(token)
  let answer: { description: string; syntaxKinds?: SyntaxKind[] } = { description: `${name}()` }
  if (recipe !== undefined) {
    const ctx: NativePlanContext = { opaque: [], unrecorded: [] }
    const plan = { chain: nativeChainToPlan(recipe, ctx) }
    try {
      const line = nativeAskRead(DIALECT, `${name}()`, {
        op: 'elements',
        method: 'describe',
        describe: method,
        plan,
        elements: [],
        tsconfig: [],
      })
      const kinds = Array.isArray(line['syntaxKinds'])
        ? line['syntaxKinds']
            .map((k: unknown): unknown =>
              typeof k === 'string' ? Reflect.get(loadedTsMorph().SyntaxKind, k) : undefined,
            )
            .filter((k): k is SyntaxKind => typeof k === 'number')
        : undefined
      if (typeof line['description'] === 'string')
        answer = {
          description: line['description'],
          ...(kinds === undefined ? {} : { syntaxKinds: kinds }),
        }
    } catch (error) {
      void error // deliberate: a recipe the engine reads no description of keeps its function's name, a label no rule reads
    }
  }
  said.set(token, answer)
  return answer
}

/** A type as ts-morph's `Type` answers it: what `factsOf` reads. */
function isTypeLike(v: unknown): v is TypeLike {
  return (
    typeof v === 'object' &&
    v !== null &&
    typeof Reflect.get(v, 'getNonNullableType') === 'function' &&
    typeof Reflect.get(v, 'getText') === 'function'
  )
}

/** A glob tree as the engine writes it in eess-ts's shape: `{ op, children }`. */
function isDeclared(v: unknown): v is DeclaredGlobs {
  return isRecord(v) && (v['op'] === 'any' || v['op'] === 'all') && Array.isArray(v['children'])
}

/**
 * A glob tree with each site's members as eess-ts's own token holds them (finding 6000): a site
 * `globAnyOf(globs, kind)` made (`importFrom()`, `onlyImportFrom()`, `dependOn()`,
 * `onlyBeImportedVia()`, …) holds `base` as a member that is `undefined`, after `kind`, which JSON
 * does not carry; every other site of a token gives its base (`resideInFolder()`'s) or is a
 * `literal` one, which holds none (`withStringArg()`'s).
 */
function withStockMembers(node: unknown): unknown {
  if (!isRecord(node)) return node
  const children = node['children']
  if (Array.isArray(children)) return { ...node, children: children.map(withStockMembers) }
  if (typeof node['glob'] !== 'string' || 'base' in node || node['kind'] === 'literal') return node
  const site: Record<string, unknown> = {}
  for (const [key, value] of Object.entries(node)) {
    site[key] = value
    if (key === 'kind') site['base'] = undefined
  }
  return site
}

/** What each token declares of its globs, asked of the engine once (finding 5211). */
const declared = new WeakMap<object, { globs: DeclaredGlobs | undefined }>()

/**
 * The globs `token` declares, as eess-ts's function put them on the predicate or condition it made
 * (`resideInFolder(glob)`'s parent-dir site): the engine's reading of its recipe, the one `globs()`
 * and `diagnose()` read in a rule. `undefined` where it declares none.
 */
function globsOf(name: string, token: object): DeclaredGlobs | undefined {
  const known = declared.get(token)
  if (known !== undefined) return known.globs
  const recipe = nativeRecipes.get(token)
  // A token eess makes inside its own call (a preset's `atPath()`) has no recipe: the engine reads
  // that preset's rules, and their globs, off its own expansion, and no caller holds the token.
  if (recipe === undefined) return undefined
  const plan = planOf(name, recipe)
  const line = nativeAskRead(DIALECT, `${name}()`, {
    op: 'elements',
    method: 'describe',
    describe: 'globs',
    plan,
    elements: [],
    tsconfig: [],
  })
  // The tree is data the engine wrote in eess-ts's shape (`{ op, children }`).
  const tree = withStockMembers(line['globs'])
  const globs = isDeclared(tree) ? tree : undefined
  declared.set(token, { globs })
  return globs
}

/** `matcher.matches(node)` asked by the caller: the engine's answer, and its warning written once. */
export function matchedBy(name: string, token: object, node: unknown): boolean {
  const said = judgedOn(name, token, 'matches', [node])
  if (typeof said['stderr'] === 'string' && !broadWarned.has(token)) {
    broadWarned.add(token)
    writeStderr(said['stderr'])
  }
  return said['value'] === true
}

/** A comment matcher's `matchedTriviaPositions(node)`: where each of the node's comments that holds starts. */
export function triviaOf(name: string, token: object, node: unknown): readonly number[] {
  const said = judgedOn(name, token, 'trivia', [node])
  return Array.isArray(said['positions'])
    ? said['positions'].filter((p): p is number => typeof p === 'number')
    : []
}

/** A finding the engine wrote, as a condition returns it: its fields, `configuration` as `bypassFilters`. */
function violationOf(v: unknown): ArchViolation {
  const r = isRecord(v) ? v : {}
  const out: Record<string, unknown> = {}
  for (const [k, x] of Object.entries(r)) if (x !== null && k !== 'kind') out[k] = x
  if (r['kind'] === 'configuration') out['bypassFilters'] = true
  return {
    rule: textOf(out['rule']),
    element: textOf(out['element']),
    file: typeof out['file'] === 'string' ? out['file'] : '',
    line: typeof out['line'] === 'number' ? out['line'] : 0,
    message: textOf(out['message']),
    ...Object.fromEntries(
      Object.entries(out).filter(
        ([k]) => !['rule', 'element', 'file', 'line', 'message'].includes(k),
      ),
    ),
  }
}

/** A predicate the engine judges: `name` is the function that made it. */
export function recordedPredicate<T>(
  name: string,
  from?: string,
  args?: ArrayLike<unknown>,
): Predicate<T> {
  const token: Predicate<T> = {
    get description(): string {
      return describedAs(name, token, 'test').description
    },
    get globs(): DeclaredGlobs | undefined {
      return globsOf(name, token)
    },
    test: (element: T): boolean =>
      testedEach(name, token, element) ??
      judgedOn(name, token, 'test', [element])['value'] === true,
  }
  return recordedAs(token, name, from, args)
}

/** A condition the engine judges: `name` is the function that made it. */
export function recordedCondition<T>(
  name: string,
  from?: string,
  args?: ArrayLike<unknown>,
): Condition<T> {
  const token: Condition<T> = {
    get description(): string {
      return describedAs(name, token, 'evaluate').description
    },
    get globs(): DeclaredGlobs | undefined {
      return globsOf(name, token)
    },
    evaluate: (elements: T[], context: ConditionContext): ArchViolation[] => {
      const said = judgedOn(name, token, 'evaluate', elements, context)
      return Array.isArray(said['violations']) ? said['violations'].map(violationOf) : []
    },
  }
  return recordedAs(token, name, from, args)
}

/**
 * A type matcher the engine applies: `name` made it. Asked of a type by the caller, the type's facts
 * are read by TypeScript's checker here, as a rule's type reads are (`factsOf`), and the engine
 * applies the matcher to them (finding 5206).
 */
export function recordedTypeMatcher(
  name: string,
  from?: string,
  args?: ArrayLike<unknown>,
): TypeMatcher {
  const token: TypeMatcher = (type): boolean => typeMatched(name, token, type)
  return recordedAs(token, name, from, args)
}

/** How many array element types down a type's facts are read for a matcher asked by the caller (`arrayOf(arrayOf(…))`). */
const TYPE_DEPTH = 16

/** `matcher(type)` asked by the caller: the engine's answer over the type's facts. */
function typeMatched(name: string, token: object, type: unknown): boolean {
  const recipe = nativeRecipes.get(token)
  if (recipe === undefined)
    return refused(
      name,
      `${name}() made where the recorder does not reach, so the engine has no recipe for it`,
    )
  if (!isTypeLike(type))
    return refused(name, `${name}() asked of a value that is not a TypeScript type`)
  const plan = planOf(name, recipe)
  // A ts-morph `Type`, read by the checker of the program it belongs to.
  const facts = factsOf(type, TYPE_DEPTH)
  return (
    nativeAskRead(DIALECT, `${name}()`, {
      op: 'elements',
      method: 'type',
      plan,
      elements: [],
      type: facts,
      tsconfig: [],
    })['value'] === true
  )
}

/**
 * `satisfyPairCondition(description, fn)`: the caller's `fn` called on each pair the engine hands
 * back; its empty layers are the engine's findings (finding 5210). Asked of layers that are not a
 * rule's two or more live ones, it declines: those findings are the engine's.
 */
export function pairsByTheCaller(
  description: string,
  fn: (pair: LayerPair) => ArchViolation | null,
): PairCondition {
  const condition: PairCondition = {
    description,
    evaluate: (pairs, context) => {
      // Fewer than two layers, or an empty one: the engine's findings (finding 5206).
      if (context.layers.length < 2 || context.layers.some((layer) => layer.files.length === 0)) {
        return pairsAsked('satisfyPairCondition', [], context, undefined, [])
      }
      return pairs.flatMap((pair) => {
        const found = fn(pair)
        return found === null ? [] : [found]
      })
    },
  }
  markEmptyByEngine(condition)
  return condition
}

/** A pair condition the engine judges over a cross-layer rule's pairs: `name` made it. */
export function recordedPairCondition(
  name: string,
  from?: string,
  args?: ArrayLike<unknown>,
): PairCondition {
  const made = args === undefined ? [] : Array.from(args)
  const token: PairCondition = {
    description: name,
    evaluate: (pairs, context) => pairsAsked(name, pairs, context, made[0], made),
  }
  return recordedAs(token, name, from, args)
}

/** A path of a layer's or a pair's file (ts-morph's `getFilePath()`). */
function pathOf(file: unknown): string {
  const path = typeof file === 'object' && file !== null ? asked(file, 'getFilePath') : undefined
  if (typeof path !== 'string')
    throw new TypeError('a layer or pair file that is not a ts-morph source file')
  return path
}

/** Layers as the engine reads them: each `{ name, pattern, files: [path…] }`. */
function layersOf(layers: unknown): unknown[] | undefined {
  if (!Array.isArray(layers)) return undefined
  return layers.map((l: unknown) => ({
    name: isRecord(l) ? l['name'] : undefined,
    pattern: isRecord(l) ? l['pattern'] : undefined,
    files: isRecord(l) && Array.isArray(l['files']) ? l['files'].map(pathOf) : [],
  }))
}

/**
 * `condition.evaluate(pairs, context)` of a cross-layer pair condition asked by the caller (finding
 * 5206): judged by the engine on the layers and pairs given; `haveConsistentExports`' extractors,
 * the caller's own functions, are called here on the pairs' files when the engine asks for their
 * symbols, as a rule calls them back.
 */
function pairsAsked(
  name: string,
  pairs: readonly LayerPair[],
  context: { readonly layers: readonly unknown[] } & ConditionContext,
  explicit: unknown,
  args: readonly unknown[],
): ArchViolation[] {
  const { layers, ...rest } = context
  const ask = (withSymbols: boolean): Record<string, unknown> =>
    nativeAskRead(DIALECT, `${name}()`, {
      op: 'elements',
      method: 'pairs',
      plan: { chain: [{ name, from: '@nielspeter/eess-ts', args: [] }] },
      elements: [],
      context: nativeDataCopy(rest),
      tsconfig: [],
      layers: layersOf(layers) ?? [],
      ...(explicit === undefined ? {} : { explicit: layersOf(explicit) ?? null }),
      pairs: pairs.map((p) => {
        const sides = {
          leftLayer: p.leftLayer,
          rightLayer: p.rightLayer,
          left: pathOf(p.left),
          right: pathOf(p.right),
        }
        if (!withSymbols) return sides
        const [extractLeft, extractRight] = args
        if (typeof extractLeft !== 'function' || typeof extractRight !== 'function')
          return refused(name, `${name}() without its two extractors`)
        const leftSymbols: unknown = Reflect.apply(extractLeft, undefined, [p.left])
        const rightSymbols: unknown = Reflect.apply(extractRight, undefined, [p.right])
        return { ...sides, leftSymbols, rightSymbols }
      }),
    })
  let said = ask(false)
  if (said['wants'] === 'symbols') said = ask(true)
  return Array.isArray(said['violations']) ? said['violations'].map(violationOf) : []
}
