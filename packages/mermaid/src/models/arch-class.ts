import type { ClassDef as AstClassDef } from '../parser/ast.js'
import type { ArchProject } from '../core/project.js'
import { nativeCollectClasses, nativeCollectRelationships } from '../native.js' // one line: eess's line numbers stay

export interface ArchClass {
  readonly node: AstClassDef
  readonly name: string
  readonly stereotypes: readonly string[]
  readonly memberNames: readonly string[]
  readonly methodNames: readonly string[]
  readonly project: ArchProject
}

export interface ArchRelationship {
  readonly source: string
  readonly target: string
  readonly arrow: string
  readonly label?: string
}

export function collectClasses(project: ArchProject): ArchClass[] {
  return nativeCollectClasses(project)
}

export function collectRelationships(project: ArchProject): ArchRelationship[] {
  return nativeCollectRelationships(project)
}
