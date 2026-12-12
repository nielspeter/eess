import type { Diagram } from './ast.js'
import { nativeRead } from '../native.js' // one line: eess's line numbers stay

export interface ReferenceDiagnostic {
  level: 'error' | 'warning'
  kind: 'unresolved-reference' | 'duplicate-class'
  message: string
  refText: string
  declaredOn: 'relationship' | 'stereotypeAssignment' | 'note'
  line?: number
}

export function validateReferences(ast: Diagram): ReferenceDiagnostic[] {
  return nativeRead('references', ast, 'validateReferences()')
}
