/** What `.expectMissing()` is told of a text beside the text itself. */
export interface ExpectMissingOptions {
  /**
   * A name that is there and is not what was meant, or several, each written as the finding shows it: `src/v2` for
   * `src/v1/**`. It is taken whether or not it is there still.
   */
  readonly not: string | readonly string[]
}
