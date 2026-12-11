/**
 * Options for module body analysis.
 */
export interface ModuleBodyOptions {
  /**
   * When true, only traverse top-level (module-scope) statements.
   * Skips class bodies, function bodies, and arrow function bodies.
   * Default: false (full file traversal).
   */
  scopeToModule?: boolean
}
