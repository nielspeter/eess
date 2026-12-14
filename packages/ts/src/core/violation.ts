import type { Node } from 'ts-morph'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import type { ArchViolation } from '@nielspeter/eess'
import { nativeTsCallOn } from '../native-call.js'

/**
 * A violation of a node the caller holds (plan 0165 Phase 2). What the node is named by and the
 * code frame at its line are the engine's reading of the node (`eess_ts_native::called`, finding
 * 5209); its file and line are what ts-morph says of the caller's own node.
 */

/** The name a violation gives a node: its own, else the declarations around it, else its kind. */
export function getElementName(node: Node): string {
  return nativeCalled('getElementName', '@nielspeter/eess-ts', nativePassed([node]), () => {
    const name = nativeTsCallOn('getElementName', node)
    return typeof name === 'string' ? name : node.getKindName()
  })
}

/** The file of a node, as ts-morph names it. */
export function getElementFile(node: Node): string {
  return nativeCalled('getElementFile', '@nielspeter/eess-ts', nativePassed([node]), () => {
    return node.getSourceFile().getFilePath()
  })
}

/** The line a node starts on, as ts-morph counts it. */
export function getElementLine(node: Node): number {
  return nativeCalled('getElementLine', '@nielspeter/eess-ts', nativePassed([node]), () => {
    return node.getStartLineNumber()
  })
}

/**
 * Create an ArchViolation from a ts-morph Node and context.
 *
 * Convenience function used by all condition implementations to produce
 * consistent violation objects.
 */
export function createViolation(
  node: Node,
  message: string,
  context: {
    rule: string
    because?: string
    suggestion?: string
    ruleId?: string
    docs?: string
  },
): ArchViolation {
  return nativeCalled(
    'createViolation',
    '@nielspeter/eess-ts',
    nativePassed([node, message, context]),
    () => {
      const line = getElementLine(node)
      const read: unknown = nativeTsCallOn('createViolation', node, [line])
      const field = (k: string): string =>
        String(typeof read === 'object' && read !== null ? Reflect.get(read, k) : '')
      return {
        rule: context.rule,
        ruleId: context.ruleId,
        element: field('element'),
        file: getElementFile(node),
        line,
        message,
        because: context.because,
        suggestion: context.suggestion,
        docs: context.docs,
        codeFrame: field('codeFrame'),
      }
    },
  )
}
