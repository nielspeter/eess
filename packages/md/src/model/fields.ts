/**
 * A labelled value in a record, read in the forms the caller names (plan 0468, proposal 017
 * block 1). eess-md has no default form: each corpus writes its labels its own way.
 *
 * | form        | reads                                    |
 * | ----------- | ---------------------------------------- |
 * | `bold`      | `**X:** v`, `**X**: v`, `__X__: v`       |
 * | `heading`   | `## X: v`, at any heading depth          |
 * | `bold-line` | `**X: v**`, a whole line in bold         |
 * | `plain`     | `X: v`                                   |
 *
 * Every form but `heading` may follow a list marker; every form may sit behind up to three spaces.
 */
export type FieldForm = 'bold' | 'heading' | 'bold-line' | 'plain'

/**
 * Where a field is read. `'header'`: the lines before the document's first heading of depth 2 or
 * more that is not a `## Label: value` heading. `{ section, depth? }` (plan 0505): the body of every
 * section whose heading matches `section` (a string exactly, or a `RegExp`, as `haveSection`
 * matches), at `depth` when given, from the line after its heading to its last line, subsections
 * included.
 */
export type FieldRegion = 'header' | { readonly section: string | RegExp; readonly depth?: number }

/** What `fields()` reads: one label (and its aliases) in the forms the caller names. */
export interface FieldOptions {
  /** The label, compared ignoring ASCII case and runs of whitespace. */
  readonly label: string
  /** Other spellings of the same label, each reported under its own name. */
  readonly aliases?: readonly string[]
  /** The forms to read. Required: eess-md has no default form. */
  readonly forms: readonly FieldForm[]
  /** Where the value ends and how it is cleaned. Replaces the default, `cleanValue`. */
  readonly value?: (raw: string) => string
  /** Splits one value into several, after `value` has cut it. */
  readonly split?: (value: string) => readonly string[]
  /**
   * `'header'`: read only the document's header, the lines before its first heading of depth 2 or
   * more that is not a `## Label: value` heading. Default: the whole document. This is narrower than
   * the region `honestyAtClose` reads its `State:` from (bug 0119). A label below the header is
   * neither read nor reported; plan 0469's `haveField` reports a value outside the region.
   * `{ section, depth? }` (plan 0505): read only inside the sections of that name; `haveField`
   * reports a document without one, and a value outside every one.
   */
  readonly region?: FieldRegion
}
