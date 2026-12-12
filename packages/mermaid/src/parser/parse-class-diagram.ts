import type { Diagram } from './ast.js'
import { nativeParse } from '../native.js' // one line: eess's line numbers stay

/** Parse a Mermaid `classDiagram` source into the generated AST. */
export function parseClassDiagram(text: string): Diagram {
  return nativeParse('class', text) // ADR-025 clause 4, finding 4591: the engine's tree, as data
}
