import type {
  ArrowFunction,
  CallExpression,
  FunctionExpression,
  GetAccessorDeclaration,
  MethodDeclaration,
  Node,
  SetAccessorDeclaration,
} from 'ts-morph'
import { loadedTsMorph } from '../ts-morph-lazy.js'
import { nativeCalled, nativeDecline, nativePassed } from '@nielspeter/eess/internal'
import type { ArchFunction } from '../models/arch-function.js'
import { fromCallableNode } from '../models/arch-function.js'
import { nativeTsCall, nodeArg } from '../native-call.js'

/**
 * Represents a callback function extracted from a call expression argument.
 * Wraps the arrow function or function expression as an ArchFunction.
 */
export interface ExtractedCallback {
  fn: ArchFunction
  callSite: CallExpression
  argIndex: number
}

/**
 * The functions handed to a call as arguments, or held by an object literal handed to it, each
 * with its argument's index; those reached through a value wrapper after the others. Which they
 * are is the engine's reading of the call (`eess_ts_native::called`, finding 5209); each is handed
 * back as the caller's own node in an `ArchFunction`.
 */
export function extractCallbacks(callExpr: CallExpression): ExtractedCallback[] {
  return nativeCalled('extractCallbacks', '@nielspeter/eess-ts', nativePassed([callExpr]), () => {
    const found: unknown = nativeTsCall('extractCallbacks', [nodeArg(callExpr)])
    const descendants = callExpr.getDescendants()
    return (Array.isArray(found) ? found : []).map((f: unknown): ExtractedCallback => {
      const at = (k: string): unknown =>
        typeof f === 'object' && f !== null ? Reflect.get(f, k) : undefined
      const node = descendants.find(
        (d) =>
          d.getKindName() === at('kind') &&
          d.getStart() === at('start') &&
          d.getEnd() === at('end'),
      )
      if (node === undefined)
        return nativeDecline(
          'eess-ts',
          'extractCallbacks()',
          'rule-kind-not-ported',
          `a callback the engine found that the caller's call does not hold (${String(at('kind'))} at ${String(at('start'))})`,
        )
      // Its name is the engine's reading (finding 5630): an object literal's function by its key
      // path, a function expression by its own name, an arrow by none.
      const name: unknown = at('name')
      const fn = fromCallableNode(callableOf(node), () =>
        typeof name === 'string' ? name : undefined,
      )
      return { fn, callSite: callExpr, argIndex: Number(at('argIndex')) }
    })
  })
}

/** A callback the engine named, as the caller's own node of its kind. */
function callableOf(
  node: Node,
):
  | ArrowFunction
  | FunctionExpression
  | MethodDeclaration
  | GetAccessorDeclaration
  | SetAccessorDeclaration {
  if (
    loadedTsMorph().Node.isArrowFunction(node) ||
    loadedTsMorph().Node.isFunctionExpression(node) ||
    loadedTsMorph().Node.isMethodDeclaration(node) ||
    loadedTsMorph().Node.isGetAccessorDeclaration(node) ||
    loadedTsMorph().Node.isSetAccessorDeclaration(node)
  )
    return node
  return nativeDecline(
    'eess-ts',
    'extractCallbacks()',
    'rule-kind-not-ported',
    `a callback the engine named that is a ${node.getKindName()}`,
  )
}
