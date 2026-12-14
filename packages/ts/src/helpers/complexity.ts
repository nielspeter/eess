import type { Node } from 'ts-morph'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeTsCallOn, nativeTsNumber } from '../native-call.js'

/**
 * Cyclomatic complexity of a node: 1, and one for each decision (`if`, `?:`, a loop, `catch`,
 * `case`) and each `&&`, `||` or `??` below it. Measured by the engine on the caller's node
 * (`eess_ts_native::called`, finding 5209).
 */
export function cyclomaticComplexity(body: Node | undefined): number {
  return nativeCalled('cyclomaticComplexity', '@nielspeter/eess-ts', nativePassed([body]), () => {
    return body === undefined
      ? nativeTsNumber('cyclomaticComplexity', [null])
      : Number(nativeTsCallOn('cyclomaticComplexity', body))
  })
}

/** How many lines of a node hold code: blank lines and comment-only lines left out. */
export function linesOfCode(node: Node): number {
  return nativeCalled('linesOfCode', '@nielspeter/eess-ts', nativePassed([node]), () => {
    return Number(nativeTsCallOn('linesOfCode', node))
  })
}
