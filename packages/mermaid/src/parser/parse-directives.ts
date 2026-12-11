import type { Diagram } from './ast.js'
import { nativeRead } from '../native.js' // one line: eess's line numbers stay

export interface DirectiveSchema {
  kind: 'schema'
  path: string
  raw: string
}

export interface DirectiveStereotype {
  kind: 'stereotype'
  name: string
  body: string
  raw: string
}

export interface DirectiveId {
  kind: 'id'
  className: string
  id: string
  raw: string
}

export interface DirectiveUnknown {
  kind: 'unknown'
  name: string
  raw: string
}

export type ParsedDirective = DirectiveSchema | DirectiveStereotype | DirectiveId | DirectiveUnknown

export interface DirectiveDiagnostic {
  level: 'warning' | 'error'
  message: string
  raw: string
}

export interface DirectiveParseResult {
  directives: ParsedDirective[]
  diagnostics: DirectiveDiagnostic[]
}

export function parseDirectives(ast: Diagram): DirectiveParseResult {
  return nativeRead('directives', ast, 'parseDirectives()')
}

export function findDirective<K extends ParsedDirective['kind']>(
  result: DirectiveParseResult,
  kind: K,
): Extract<ParsedDirective, { kind: K }>[] {
  return result.directives.filter(
    (d): d is Extract<ParsedDirective, { kind: K }> => d.kind === kind,
  )
}
