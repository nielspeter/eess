import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import { recordBuilder, refusedAtCall } from '../native-record.js' // one line: eess's line numbers stay
import type { Corpus } from '../corpus.js'
import type { MdPointer } from '../model/pointers.js'
import type { PointerResolveOptions } from '../conditions/pointer-resolve.js'

/** A code-pointer element: a pointer occurrence plus its containing document. */
export type { MdPointer } from '../model/pointers.js'

/**
 * Rule builder over the corpus's `path:line` code pointers.
 */
export class PointerRuleBuilder extends CorpusRuleBuilder<MdPointer> {
  constructor(corpus: Corpus) {
    super(corpus)
    recordBuilder(this, 'pointers', nativePassed([corpus]))
  } // ADR-025 clause 2: a builder records its plan as it is made

  /** Filter to pointers in live documents (not in a frozen folder). */
  areLive(): this {
    return this.copy()
  }

  /** Filter to pointers in frozen documents (historical records). */
  areFrozen(): this {
    return this.copy()
  }

  /**
   * Condition: pointers resolve to a real file with the line in range. By
   * default a pointer resolves by unique path-suffix (`admin/index.vue` matches
   * the one file ending in it); pass `{ paths: 'exact' }` to require full
   * repo-relative paths.
   */
  resolve(_options?: PointerResolveOptions): this {
    refusedAtCall(this, 'resolve', [_options])
    return this.copy()
  }
}
nativeSteps(PointerRuleBuilder)

/** Entry point: build rules over the corpus's code pointers. */
export function pointers(corpus: Corpus): PointerRuleBuilder {
  return new PointerRuleBuilder(corpus)
}
