import type { Diagram } from '../parser/ast.js'

export interface ArchProject {
  readonly source: string
  readonly filePath?: string
  readonly ast: Diagram
}
