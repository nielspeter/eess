import type { ErDiagram } from '../parser/ast.js'
import { nativeRead } from '../native.js' // one line: eess's line numbers stay

/** An attribute of an ER entity, as the model layer exposes it. */
export interface ErAttributeInfo {
  readonly type: string
  readonly name: string
  /** Key constraints (`PK` / `FK` / `UK`), in declaration order. */
  readonly keys: readonly string[]
  /** The trailing quoted comment, unquoted — `undefined` when absent. */
  readonly comment?: string
}

/** An ER entity: a declared block, an implicit relationship endpoint, or both. */
export interface ErEntityInfo {
  readonly name: string
  readonly attributes: readonly ErAttributeInfo[]
  /** `true` when the entity has a declared block (`Name { … }`). */
  readonly declared: boolean
}

/** A relationship between two entities. */
export interface ErRelationshipInfo {
  readonly lhs: string
  readonly rhs: string
  readonly cardinality: string
  readonly label?: string
}

/**
 * Collect the diagram's entities — declared blocks unioned with implicit
 * relationship endpoints (Mermaid allows both), keyed by name.
 */
export function collectEntities(ast: ErDiagram): ErEntityInfo[] {
  return nativeRead('entities', ast, 'collectEntities()')
}

/** Collect the diagram's relationships. */
export function collectErRelationships(ast: ErDiagram): ErRelationshipInfo[] {
  return nativeRead('erRelationships', ast, 'collectErRelationships()')
}
