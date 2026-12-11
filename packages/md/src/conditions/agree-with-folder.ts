import { type Direction } from '@nielspeter/eess'
import type { FieldOptions } from '../model/fields.js'

/** One group: the values that belong in its folders (plan 0495). */
export interface FolderGroup {
  /** Compared with the document's value after `normalize`. */
  readonly values: readonly string[]
  /**
   * Globs relative to the corpus's `cwd`, as `resideInFolder` takes them; or `'rest'`: every
   * selected document that is in no other group's folders. At most one group per rule is `'rest'`.
   */
  readonly folders: readonly string[] | 'rest'
}

/** What `agreeWithFolder` asks of a document (plan 0495, proposal 017 block 5). */
export interface AgreeWithFolderOptions {
  /** Read as `fields()` reads it and resolved as `haveField` resolves it. One value per document. */
  readonly field: Omit<FieldOptions, 'split'>
  readonly groups: readonly FolderGroup[]
  /**
   * The kernel's `Direction`. Left is the value, right is the folder:
   * - `'left-to-right'` (value → folder): a document whose value is in a group sits in one of that
   *   group's folders;
   * - `'right-to-left'` (folder → value): a document in a group's folders carries one of that
   *   group's values;
   * - `'both'`.
   */
  readonly direction: Direction
  /** Applied to the value read and to every declared value before they are compared. Default: none. */
  readonly normalize?: (value: string) => string
}
