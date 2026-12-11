import type { Corpus } from '../corpus.js'
import { nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import type { SectionTableOptions } from '../conditions/section.js'
import type { MdSectionElement } from '../model/sections.js'
import type { SectionCodeBlockOptions, SubsectionOptions } from '../predicates/section.js'
import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { recordBuilder, refusedAtCall } from '../native-record.js' // one line: eess's line numbers stay

export type { MdSectionElement } from '../model/sections.js'
export type { SectionCodeBlockOptions, SubsectionOptions } from '../predicates/section.js'
export type { SectionTableOptions } from '../conditions/section.js'

/**
 * Rule builder over the corpus's sections (plan 0496): every heading at a document's top level,
 * with the lines it governs, so a requirement can be stated per section.
 *
 * ```ts
 * sections(c).that().areNamed(/^Phase \d+/).should().haveSubsection('Files changed').check()
 * ```
 *
 * Every section name a rule reads (`areNamed`, `areInSection`, `haveSubsection`) is scanned in the
 * documents the rule can see: a heading that misses a string name only by case or spacing, and a
 * heading of the name inside a list item or blockquote (which does not start a section), are
 * findings of this rule, whatever it examined.
 */
export class SectionRuleBuilder extends CorpusRuleBuilder<MdSectionElement> {
  constructor(corpus: Corpus) {
    super(corpus)
    recordBuilder(this, 'sections', nativePassed([corpus]))
  } // ADR-025 clause 2: a builder records its plan as it is made

  /** Filter to sections whose heading text matches: a string exactly, or a `RegExp`, as `haveSection` matches. */
  areNamed(_name: string | RegExp): this {
    return this.copy()
  }

  /** Filter to sections whose heading level is `depth` (1 to 6; anything else is refused). */
  areAtDepth(_depth: number): this {
    refusedAtCall(this, 'areAtDepth', [_depth])
    return this.copy()
  }

  /**
   * Filter to sections under a heading matching `name`, at any depth above them: the meaning
   * `links().areInSection()` has.
   */
  areInSection(_name: string | RegExp): this {
    return this.copy()
  }

  /**
   * Dual-use: after `.that()`, the sections that contain a section of `name`; after `.should()`,
   * every selected section must contain one. With `depth`, only a subsection at that level counts.
   */
  haveSubsection(_name: string | RegExp, _options: SubsectionOptions = {}): this {
    refusedAtCall(this, 'haveSubsection', [_name, _options])
    return this.copy()
  }

  /**
   * Assert every selected section contains a table with the columns. `docs().haveTable({ section })`
   * passes when any table under a heading of the name has them; this asserts it of each section.
   */
  haveTable(_options: SectionTableOptions): this {
    refusedAtCall(this, 'haveTable', [_options])
    return this.copy()
  }

  /**
   * Dual-use (plan 0522): the section holds something after its heading, subsections included: a
   * block other than a heading, a thematic break or an HTML comment.
   */
  haveContent(): this {
    return this.copy()
  }

  /** Dual-use (plan 0522): the section holds a code block, tagged `lang` when given (any letter case). */
  haveCodeBlock(_options: SectionCodeBlockOptions = {}): this {
    return this.copy()
  }

  /** Dual-use (plan 0522): the section holds a list item, at any depth. */
  haveListItem(): this {
    return this.copy()
  }

  /**
   * Dual-use (plan 0522): the section holds a link, as `links()` reads one: inline, reference-style,
   * or an `href` in raw HTML. A section whose only links are HTML links eess-md cannot read is
   * undecided (plan 0580): reported, never "holds no link" and never silently selected.
   */
  haveLink(): this {
    return this.copy()
  }

  /**
   * Dual-use (plan 0522): the section holds a code pointer, as `pointers()` reads one. Whether it is
   * live is `pointers(c).that().satisfy(inSections(…)).should().resolve()`, a second rule.
   */
  haveCodePointer(): this {
    return this.copy()
  }
}
nativeSteps(SectionRuleBuilder)

/** Entry point: build rules over the corpus's sections (plan 0496). */
export function sections(corpus: Corpus): SectionRuleBuilder {
  return new SectionRuleBuilder(corpus)
}
