import type { Corpus } from '../corpus.js'
import { nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import type { ReadBox, TaskItemOptions } from '../model/task-items.js'
import { ownMarks } from '../native-functions.js'
import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { recordBuilder, refusedAtCall } from '../native-record.js' // one line: eess's line numbers stay

/** A box a `taskItems()` rule sees: read as open, done or unjudged, with its document. */
export type MdTaskItem = ReadBox

/**
 * Rule builder over the corpus's boxes: GFM's `- [ ]` / `- [x]`, and the marks the caller declares
 * (plan 0454). A box with a mark no one declared, or a near-GFM box, is never an element: a rule
 * whose predicates reach it reports it.
 */
export class TaskItemRuleBuilder extends CorpusRuleBuilder<MdTaskItem> {
  constructor(corpus: Corpus, options?: TaskItemOptions) {
    super(corpus)
    const given = nativePassed([corpus, options])
    if (options === undefined) options = {}
    recordBuilder(this, 'taskItems', given) // ADR-025 clause 2: a builder records its plan as it is made
    refusedAtCall(undefined, 'taskItems', [corpus, ownMarks(options)])
  }

  /** Filter to open boxes: `[ ]`, and every mark declared `'open'`. */
  areOpen(): this {
    return this.copy()
  }

  /** Filter to done boxes: `[x]`, and every mark declared `'done'`. */
  areChecked(): this {
    return this.copy()
  }

  /**
   * Dual-use (plan 0503): after `.that()`, the boxes whose text matches `re`; after `.should()`,
   * every selected box's text must match, and one that does not is a finding quoting it. A box's
   * text is all of its own content, its nested boxes excepted (bug 0507). `g` and `y` are dropped.
   */
  haveTextMatching(_re: RegExp): this {
    return this.copy()
  }
}
nativeSteps(TaskItemRuleBuilder)

/**
 * Entry point: build rules over the corpus's boxes. Declare each box mark beyond GFM's in `marks`,
 * open, done or unjudged: `taskItems(c, { marks: { '~': 'open', '?': 'unjudged' } })`.
 */
export function taskItems(corpus: Corpus, options: TaskItemOptions = {}): TaskItemRuleBuilder {
  return new TaskItemRuleBuilder(corpus, options)
}
