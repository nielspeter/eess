import type { ErDiagram } from './ast.js'
import { nativeParse } from '../native.js' // one line: eess's line numbers stay

/** Parse a Mermaid `erDiagram` source into the generated AST (plan 0069 Phase 3). */
export function parseErDiagram(text: string): ErDiagram {
  return nativeParse('er', text) // ADR-025 clause 4, finding 4591: the engine's tree, as data
}
