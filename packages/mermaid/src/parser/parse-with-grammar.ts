/**
 * The error a parse of a class or ER diagram throws, with every diagnostic eess-mermaid-native's
 * parser reported (lexer errors with their line and column, then parser errors).
 */
export class MermaidParseError extends Error {
  constructor(public readonly errors: readonly string[]) {
    super(`eess-mermaid parse failed:\n${errors.join('\n')}`)
    this.name = 'MermaidParseError'
  }
}
