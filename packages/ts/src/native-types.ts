/**
 * The type reads of eess-ts's `functions()` conditions and predicates the native engine judges
 * (`haveReturnTypeMatching`, `acceptParameterOfType`, `notAcceptParameterOfType`, `followPattern`,
 * `haveReturnType`, `haveParameterOfType`, `resolvers()`' `resolveFieldReturning`), answered by
 * TypeScript's own checker (decision 4344): for each function the engine names, the facts of each
 * type eess-ts reads there, as ts-morph's `Type` answers them over the same compiler objects. The
 * engine judges with them; nothing here decides a verdict.
 *
 * `{"call": "typeReads", "read": {"of", "properties"?, "depth"}, "elements": [function…]}` →
 * `{"results": [answer…]}`, one per function: `of: "return"`, the facts of `getReturnType()`;
 * `"parameters"`, the facts of each of `getParameters()`'s type, each parameter the engine named
 * found by its span (`params`, finding 5983); `"returnShape"`, `followPattern`'s read of each
 * property named (`missing`, `undeclared`, or its `type`).
 */
import type { ts } from 'ts-morph'
import { EessViewError, type NodeCore, type Views } from './native-view.js'
import { ViewWanted, typeArgumentsOf, type Checker } from './native-checker.js'
import { rec, list, str, num, messageOf, member } from './native-read.js'

/** A span the engine names (`eess-ts-span-kinds`), read; `undefined` for none. */
function spanOf(v: unknown): { start: number; end: number; kinds: string[] } | undefined {
  const s = rec(v)
  const start = num(s['start'])
  const end = num(s['end'])
  if (start === undefined || end === undefined) return undefined
  return { start, end, kinds: list(s['kinds']).filter((k): k is string => typeof k === 'string') }
}

/** The span of an element of a file whose view the engine does not build (`eess-ts-spanned-element`, finding 4931). */
function spannedAt(
  h: Record<string, unknown>,
): { start: number; end: number; kinds: string[] } | undefined {
  return 'at' in h ? spanOf(h['at']) : undefined
}

/**
 * A function's function-like node in the checker's program, by the spans the engine names (finding
 * 4931): the nearest ancestor with a kind among `fn.kinds` of the node spanning its body, or, with no
 * body, the node itself where its kind is among them, as the host's own project finds it.
 */
function functionLikeAt(
  c: Checker,
  file: string,
  at: { start: number; end: number; kinds: string[] },
  fn: Record<string, unknown>,
  name: string | undefined,
): ts.Node {
  const like = list(fn['kinds']).filter((k): k is string => typeof k === 'string')
  const body = spanOf(fn['body'])
  const node = c.nodeAt(file, at, 'typeReads')
  if (body === undefined) {
    if (like.includes(c.kindName(node))) return node
  } else {
    for (
      let up: ts.Node | undefined = c.nodeAt(file, body, 'typeReads').parent;
      up !== undefined;
      up = up.parent
    )
      if (like.includes(c.kindName(up))) return up
  }
  throw new EessViewError(
    `a type read of the function ${name ?? '<anonymous>'} (${file}), which the native view has no function-like node of`,
  )
}

/** What eess-ts's type matchers read of a type: its text, and its non-nullable type's facts. */
interface Facts {
  text: string
  nonNullable: {
    text: string
    string: boolean
    number: boolean
    boolean: boolean
    array: boolean
    union: { members: number; literals: number } | null
    stringLiteral: string | null
    element: Facts | null
  }
}

/** What `factsOf` reads of a type: ts-morph's `Type`, or the native view's (`TypeView`). */
export interface TypeLike {
  getText(): string
  getNonNullableType(): TypeLike
  isUnion(): boolean
  getUnionTypes(): TypeLike[]
  isArray(): boolean
  getArrayElementType(): TypeLike | undefined
  isString(): boolean
  isNumber(): boolean
  isBoolean(): boolean
  isStringLiteral(): boolean
  isNumberLiteral(): boolean
  getLiteralValue(): unknown
}

/** `type`'s facts; an array's element type to `depth` arrays down (`arrayOf()`). */
export function factsOf(type: TypeLike, depth: number): Facts {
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
      union:
        members === undefined
          ? null
          : {
              members: members.length,
              literals: members.filter((m) => m.isStringLiteral() || m.isNumberLiteral()).length,
            },
      stringLiteral: t.isStringLiteral() ? String(t.getLiteralValue()) : null,
      element: element === undefined ? null : factsOf(element, depth - 1),
    },
  }
}

/**
 * `followPattern`'s read of a return type (`conditions/pattern.ts`): `Promise<T>` read as `T`; per
 * property, `type.getProperty(name)`, and its type at the type's first declaration, else the
 * property's (`getTypeAtLocation`).
 */
function shapeOf(c: Checker, returned: ts.Type, properties: string[], depth: number): unknown[] {
  let type = returned
  if (c.text(type).startsWith('Promise<')) {
    const typeArgs = c.type(type).getTypeArguments()
    // ts-morph's `getTypeArguments()` (the view's `TypeView`, over the same compiler call).
    if (typeArgs.length === 1) type = typeArgumentsOf(c, type)[0] ?? type
  }
  return properties.map((name) => {
    const prop = type.getProperties().find((s) => s.getName() === name)
    if (prop === undefined) return { missing: true }
    const typeDeclarations = type.getSymbol()?.getDeclarations()
    const propDeclarations = prop.getDeclarations() ?? []
    const declaration =
      (typeDeclarations !== undefined && typeDeclarations.length > 0
        ? typeDeclarations[0]
        : undefined) ?? (propDeclarations.length > 0 ? propDeclarations[0] : undefined)
    if (declaration === undefined) return { undeclared: true }
    return { type: factsOf(c.type(c.checker.getTypeOfSymbolAtLocation(prop, declaration)), depth) }
  })
}

/** The reads of a `classes()` or `types()` element (finding 4682), as eess-ts reads them. */
const ELEMENT_READS = new Set(['typeProperties', 'propertyType', 'classParameters', 'heritage'])

/** eess-ts's `isPropertyReadonly` (`conditions/members.ts`): a declaration written `readonly`, or the symbol's `CheckFlags.Readonly` (8). */
function readonlyOf(c: Checker, prop: ts.Symbol): boolean {
  const written = (prop.getDeclarations() ?? []).some(
    (d) =>
      (c.ts.isPropertySignature(d) || c.ts.isPropertyDeclaration(d)) &&
      (c.ts.getModifiers(d) ?? []).some((m) => m.kind === c.ts.SyntaxKind.ReadonlyKeyword),
  )
  if (written) return true
  const flags = num(rec(member(prop, 'links'))['checkFlags'])
  return flags !== undefined && (flags & 8) !== 0
}

/** A heritage clause as `extendType` reads it: its text, and the name of the symbol its type resolves to. */
function clauseOf(
  c: Checker,
  ext: ts.ExpressionWithTypeArguments,
): { text: string; resolved: string | null } {
  return {
    text: ext.getText(ext.getSourceFile()),
    resolved: c.checker.getTypeAtLocation(ext).getSymbol()?.getName() ?? null,
  }
}

/** An interface's `extends` clauses. */
function extendsOf(
  c: Checker,
  node: ts.InterfaceDeclaration,
): readonly ts.ExpressionWithTypeArguments[] {
  return (node.heritageClauses ?? [])
    .filter((h) => h.token === c.ts.SyntaxKind.ExtendsKeyword)
    .flatMap((h) => h.types)
}

/** Every clause `clausesReach` (`helpers/heritage.ts`) walks from `clauses`, `seen` shared. */
function reached(
  c: Checker,
  clauses: readonly ts.ExpressionWithTypeArguments[],
  seen: Set<ts.Node>,
  out: { text: string; resolved: string | null }[],
): { text: string; resolved: string | null }[] {
  for (const ext of clauses) {
    out.push(clauseOf(c, ext))
    for (const d of c.checker.getTypeAtLocation(ext).getSymbol()?.getDeclarations() ?? []) {
      if (!c.ts.isInterfaceDeclaration(d) || seen.has(d)) continue
      seen.add(d)
      reached(c, extendsOf(c, d), seen, out)
    }
  }
  return out
}

/** The type references of an alias's intersection, as `intersectionNames` reads them (parentheses looked through). */
function intersectionOf(c: Checker, node: ts.TypeNode | undefined, out: unknown[]): unknown[] {
  if (node === undefined) return out
  if (c.ts.isParenthesizedTypeNode(node)) return intersectionOf(c, node.type, out)
  if (!c.ts.isIntersectionTypeNode(node)) return out
  for (const part of node.types) {
    if (c.ts.isParenthesizedTypeNode(part)) {
      intersectionOf(c, part, out)
      continue
    }
    if (!c.ts.isTypeReferenceNode(part)) continue
    const symbol = c.checker.getTypeAtLocation(part).getSymbol()
    const clauses = (symbol?.getDeclarations() ?? [])
      .filter((d): d is ts.InterfaceDeclaration => c.ts.isInterfaceDeclaration(d))
      .flatMap((d) => reached(c, extendsOf(c, d), new Set([d]), []))
    out.push({
      name: part.typeName.getText(part.getSourceFile()),
      symbol: symbol?.getName() ?? null,
      clauses,
    })
  }
  return out
}

/**
 * The type at each span the engine sent (`[start, end]`, UTF-16) of a node of `kind` in `file`: the
 * parameters or properties it chose and named, typed by TypeScript's checker (findings 5956's E16,
 * 5983). None sent is refused by name.
 */
function typesAt(c: Checker, file: string, spans: unknown, kind: string, where: string): ts.Type[] {
  if (!Array.isArray(spans))
    throw new EessViewError(`a type read of ${where}: the engine sent no spans to type`)
  return spans.map((p: unknown) => {
    const [start, end] = list(p)
    return c.checker.getTypeAtLocation(
      c.nodeAt(file, { start: Number(start), end: Number(end), kinds: [kind] }, 'typeReads'),
    )
  })
}

/**
 * A `classes()` or `types()` element's read (finding 4682): `typeProperties`, each of
 * `getType().getProperties()`; `propertyType`, `getProperty(name)`'s type at the element;
 * `classParameters`, the type of each parameter of `getConstructors()`, `getMethods()`,
 * `getSetAccessors()` the engine chose and named (`params`, their spans); `heritage`, what
 * `extendType` resolves. ts-morph's reads over the same compiler objects.
 */
function elementRead(
  c: Checker,
  read: { of: string | undefined; property?: string; depth: number },
  node: ts.Node,
  where: string,
  params?: unknown,
): unknown {
  // Only the reads that ask the element's type ask it, and a property is found among its properties
  // (ts-morph's `Type.getProperty`), as eess-ts asks: the checker numbers what it makes in the order
  // it is asked, and a union's order and a unique symbol's name follow those numbers (finding 5572).
  const type = (): ts.Type => c.checker.getTypeAtLocation(node)
  if (read.of === 'typeProperties')
    return type()
      .getProperties()
      .map((p) => ({ name: p.getName(), readonly: readonlyOf(c, p) }))
  if (read.of === 'propertyType') {
    const prop =
      read.property === undefined
        ? undefined
        : type()
            .getProperties()
            .find((p) => p.getName() === read.property)
    return prop === undefined
      ? null
      : factsOf(c.type(c.checker.getTypeOfSymbolAtLocation(prop, node)), read.depth)
  }
  if (read.of === 'classParameters') {
    if (!c.ts.isClassDeclaration(node))
      throw new EessViewError(
        `a parameter read of ${where}, which is not a class in TypeScript's program`,
      )
    // The parameters the engine chose and named, by their spans: each one's type (finding 5956's E16).
    return typesAt(c, node.getSourceFile().fileName, params, 'Parameter', where).map((t) =>
      factsOf(c.type(t), read.depth),
    )
  }
  if (c.ts.isInterfaceDeclaration(node))
    return { clauses: reached(c, extendsOf(c, node), new Set([node]), []) }
  if (c.ts.isTypeAliasDeclaration(node))
    return { text: c.text(type()), intersection: intersectionOf(c, node.type, []) }
  throw new EessViewError(
    `a heritage read of ${where}, which is neither an interface nor a type alias in TypeScript's program`,
  )
}

/**
 * A class's or a type's read (finding 4682) of a native view the caller holds outside a rule
 * (`subjects()`' elements handed to `condition.evaluate()`, `predicate.test()`; finding 5550): its
 * node in the checker's program of the project its handle names, read as a rule's elements are.
 */
export function viewElementRead(
  read: Record<string, unknown>,
  view: NodeCore,
  params?: unknown,
): unknown {
  const where = `a class or type of ${view._file.data.path}`
  const views = view._file.owner
  if (views === undefined)
    throw new EessViewError(
      `a type read of ${where}: this view was made without a handle, so it has no type checker`,
    )
  const c = views.checker((why) => {
    throw new EessViewError(`a type read of ${where}: ${why}`)
  })
  return elementRead(
    c,
    { of: str(read['of']), property: str(read['property']), depth: num(read['depth']) ?? 0 },
    c.nodeOf(view, 'typeReads'),
    where,
    params,
  )
}

/**
 * `noAnyProperties()`'s read of a class view the caller holds (finding 5983): `getType().getText()`
 * of each property declaration the engine sent the span of (`props`), by its view's checker.
 */
export function viewPropertyTypes(view: NodeCore, props: unknown): string[] {
  const where = `the properties of a class of ${view._file.data.path}`
  const views = view._file.owner
  if (views === undefined)
    throw new EessViewError(
      `a type read of ${where}: this view was made without a handle, so it has no type checker`,
    )
  const c = views.checker((why) => {
    throw new EessViewError(`a type read of ${where}: ${why}`)
  })
  return typesAt(
    c,
    c.nodeOf(view, 'typeReads').getSourceFile().fileName,
    props,
    'PropertyDeclaration',
    where,
  ).map((t) => c.text(t))
}

/** The engine's `typeReads` call: each function's types, from the rule's TypeScript checker. */
export function typeReads(call: Record<string, unknown>, views: Views): Record<string, unknown> {
  try {
    const asked = rec(call['read'])
    const read = {
      of: str(asked['of']),
      properties: list(asked['properties']).filter((p): p is string => typeof p === 'string'),
      property: str(asked['property']),
      depth: num(asked['depth']) ?? 0,
    }
    const depth = read.depth
    let checker: Checker | undefined
    const results = list(call['elements']).map((handed) => {
      const h = rec(handed)
      if (ELEMENT_READS.has(read.of ?? '')) {
        const file = String(h['file'])
        const at = h['node']
        const span = spannedAt(h)
        const where = `a class or type of ${file}`
        if (typeof at !== 'number' && span === undefined)
          throw new EessViewError(`a type read of ${where} the native view has no node of`)
        checker ??= views.checker((why) => {
          throw new EessViewError(`a type read of ${where}: ${why}`)
        })
        const node =
          span === undefined
            ? checker.nodeOf(views.node(file, Number(at)), 'typeReads')
            : checker.nodeAt(file, span, 'typeReads')
        return elementRead(checker, read, node, where, h['params'])
      }
      // `noAnyProperties()`: `getType().getText()` of each of a class's `getProperties()` (its
      // property declarations, static or not, in order), each the engine sent the span of (finding 5983).
      if (read.of === 'properties') {
        const file = String(h['file'])
        const where = `the properties of a class (${file})`
        checker ??= views.checker((why) => {
          throw new EessViewError(`a type read of ${where}: ${why}`)
        })
        const c = checker
        return typesAt(c, file, h['props'], 'PropertyDeclaration', where).map((t) => c.text(t))
      }
      const e = { file: String(h['file']), fn: h['fn'], name: str(h['name']) }
      const span = spannedAt(h)
      if (typeof e.fn !== 'number' && span === undefined)
        throw new EessViewError(
          `a type read of the function ${e.name ?? '<anonymous>'} (${e.file}), which the native view has no function-like node of`,
        )
      checker ??= views.checker((why) => {
        throw new EessViewError(
          `a type read of the function ${e.name ?? '<anonymous>'} (${e.file}): ${why}`,
        )
      })
      const c = checker
      // Each parameter the engine named, by its span (finding 5983): its type.
      if (read.of === 'parameters')
        return typesAt(
          c,
          e.file,
          h['params'],
          'Parameter',
          `the parameters of ${e.name ?? '<anonymous>'} (${e.file})`,
        ).map((t) => factsOf(c.type(t), depth))
      const node =
        span === undefined
          ? c.nodeOf(views.node(e.file, Number(e.fn)), 'typeReads')
          : functionLikeAt(c, e.file, span, rec(h['fn']), e.name)
      const returned = c.returnType(node)
      if (read.of === 'return') return factsOf(c.type(returned), depth)
      if (read.of === 'returnShape') return shapeOf(c, returned, read.properties, depth)
      throw new EessViewError(`a type read the host does not answer: ${String(read.of)}`)
    })
    return { results }
  } catch (error) {
    if (error instanceof EessViewError) return { declined: `${error.name}: ${error.message}` }
    // A file the checker named that this handle holds no view of: asked of the engine (`answerHost`).
    if (error instanceof ViewWanted) return { results: [] }
    return { threw: messageOf(error) }
  } finally {
    views.release()
  }
}
