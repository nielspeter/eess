/**
 * The reads of a `classes()` or `types()` element the engine asks of the checker (finding 4682),
 * over the ts-morph nodes a caller holds (`condition.evaluate(elements)`, `predicate.test(element)`):
 * what eess-ts's own conditions and predicates read there, its facts only. The engine judges.
 * A rule's elements are read the same way over the native view's checker (`native-types.ts`), and
 * so is a native view a caller holds (finding 5550).
 */
import type {
  Node,
  SyntaxKind,
  ExpressionWithTypeArguments,
  Symbol as TsSymbol,
  TypeNode,
} from 'ts-morph'
import { loadedTsMorph } from './ts-morph-lazy.js'
import { factsOf, viewElementRead, viewPropertyTypes } from './native-types.js'
import { NodeCore } from './native-view.js'
import { member, rec, num, list } from './native-read.js'

/** The reads of a class or a type. */
export const ELEMENT_READS = new Set([
  'typeProperties',
  'propertyType',
  'classParameters',
  'heritage',
])

interface Clause {
  text: string
  resolved: string | null
}

/** eess-ts's `isPropertyReadonly` (`conditions/members.ts`). */
function readonlyOf(prop: TsSymbol): boolean {
  if (
    prop
      .getDeclarations()
      .some(
        (d) =>
          (loadedTsMorph().Node.isPropertySignature(d) ||
            loadedTsMorph().Node.isPropertyDeclaration(d)) &&
          d.isReadonly(),
      )
  )
    return true
  const flags = num(rec(member(prop.compilerSymbol, 'links'))['checkFlags'])
  return flags !== undefined && (flags & 8) !== 0
}

/** Every clause `clausesReach` (`helpers/heritage.ts`) walks from `clauses`, `seen` shared. */
function reached(
  clauses: readonly ExpressionWithTypeArguments[],
  seen: Set<Node>,
  out: Clause[],
): Clause[] {
  for (const ext of clauses) {
    out.push({ text: ext.getText(), resolved: ext.getType().getSymbol()?.getName() ?? null })
    for (const d of ext.getType().getSymbol()?.getDeclarations() ?? []) {
      if (!loadedTsMorph().Node.isInterfaceDeclaration(d) || seen.has(d)) continue
      seen.add(d)
      reached(d.getExtends(), seen, out)
    }
  }
  return out
}

/** The type references of an alias's intersection, as `intersectionNames` reads them. */
function intersectionOf(node: TypeNode | undefined, out: unknown[]): unknown[] {
  if (node === undefined) return out
  if (loadedTsMorph().Node.isParenthesizedTypeNode(node))
    return intersectionOf(node.getTypeNode(), out)
  if (!loadedTsMorph().Node.isIntersectionTypeNode(node)) return out
  for (const part of node.getTypeNodes()) {
    if (loadedTsMorph().Node.isParenthesizedTypeNode(part)) {
      intersectionOf(part, out)
      continue
    }
    if (!loadedTsMorph().Node.isTypeReference(part)) continue
    const symbol = part.getType().getSymbol()
    const clauses = (symbol?.getDeclarations() ?? []).flatMap((d) =>
      loadedTsMorph().Node.isInterfaceDeclaration(d)
        ? reached(d.getExtends(), new Set([d]), [])
        : [],
    )
    out.push({ name: part.getTypeName().getText(), symbol: symbol?.getName() ?? null, clauses })
  }
  return out
}

/**
 * The caller's own node of `kind` under `el` at each span the engine sent (`[start, end]`, UTF-16,
 * as ts-morph counts): what it chose and named (finding 5983); `undefined` where one is not found.
 */
function nodesAt(el: Node, spans: unknown, kind: SyntaxKind): Node[] | undefined {
  if (!Array.isArray(spans)) return undefined
  const under = el.getDescendantsOfKind(kind)
  const found: Node[] = []
  for (const p of spans) {
    const [start, end] = list(p)
    const node = under.find((n) => n.getStart() === start && n.getEnd() === end)
    if (node === undefined) return undefined
    found.push(node)
  }
  return found
}

/**
 * `noAnyProperties()`'s read of a class the caller holds (finding 5983): `getType().getText()` of
 * each property declaration the engine sent the span of (`props`); `undefined` where the element is
 * not a class or a span names none of its properties.
 */
export function propertyTypes(el: unknown, props: unknown): string[] | undefined {
  if (el instanceof NodeCore) return viewPropertyTypes(el, props)
  if (!loadedTsMorph().Node.isNode(el) || !loadedTsMorph().Node.isClassDeclaration(el))
    return undefined
  return nodesAt(el, props, loadedTsMorph().SyntaxKind.PropertyDeclaration)?.map((p) =>
    p.getType().getText(),
  )
}

/**
 * One element's answer to a read; `undefined` where the element is not what the read reads.
 * `params`: a class's parameters the engine chose and named, by their spans (finding 5983).
 */
export function elementRead(read: Record<string, unknown>, el: unknown, params?: unknown): unknown {
  // A native view (`subjects()`' elements): read over the checker as a rule's elements are (finding 5550).
  if (el instanceof NodeCore) return viewElementRead(read, el, params)
  if (!loadedTsMorph().Node.isNode(el)) return undefined
  const depth = num(read['depth']) ?? 0
  switch (read['of']) {
    case 'typeProperties':
      return el
        .getType()
        .getProperties()
        .map((p) => ({ name: p.getName(), readonly: readonlyOf(p) }))
    case 'propertyType': {
      const name = read['property']
      const prop = typeof name === 'string' ? el.getType().getProperty(name) : undefined
      return prop === undefined ? null : factsOf(prop.getTypeAtLocation(el), depth)
    }
    case 'classParameters':
      if (!loadedTsMorph().Node.isClassDeclaration(el)) return undefined
      return nodesAt(el, params, loadedTsMorph().SyntaxKind.Parameter)?.map((p) =>
        factsOf(p.getType(), depth),
      )
    case 'heritage':
      if (loadedTsMorph().Node.isInterfaceDeclaration(el))
        return { clauses: reached(el.getExtends(), new Set([el]), []) }
      if (loadedTsMorph().Node.isTypeAliasDeclaration(el))
        return { text: el.getType().getText(), intersection: intersectionOf(el.getTypeNode(), []) }
      return undefined
    default:
      return undefined
  }
}
