import type { Node } from 'ts-morph'

/** A function an object literal holds, and the keys that lead to it. */
export interface ObjectLiteralFunction {
  readonly node: Node
  readonly keyPath: readonly string[]
}
