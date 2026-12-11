/** What `agreeWithPath` asks of a document (plan 0556, proposal 017 block 16). */
export interface AgreeWithPathOptions {
  /**
   * Matched against the document's path relative to the corpus's `cwd`; its named group `value` is
   * the path's value, as `mentions()` reads its pattern's named groups.
   */
  readonly path: RegExp
  /** Matched against the title as `haveTitle()` reads it; its named group `value` is the title's value. */
  readonly title: RegExp
  /** Applied to both values before they are compared. Default: none (exact strings). */
  readonly normalize?: (value: string) => string
}
