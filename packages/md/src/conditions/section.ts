/** What the section `haveTable` takes: the columns only. The section is the selection. */
export interface SectionTableOptions {
  /** Each regex must match at least one header cell. */
  readonly columns: readonly RegExp[]
}
