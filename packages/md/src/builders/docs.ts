import type { Corpus } from '../corpus.js'
import { nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import { type HaveFieldOptions } from './have-field.js'
import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { recordBuilder, refusedAtCall } from '../native-record.js' // one line: eess's line numbers stay
import type { MdDocument } from '../model/document.js'
import type { HaveSectionOptions, HaveTableOptions } from '../conditions/structure.js'
import type { AgreeWithFolderOptions } from '../conditions/agree-with-folder.js'
import type { AgreeWithPathOptions } from '../conditions/agree-with-path.js'

/**
 * Rule builder over the corpus's markdown documents.
 *
 * `.that()` methods filter documents (predicates); `.should()` methods assert
 * over them (conditions). `haveSection` is a single phase-dispatched method —
 * a predicate after `.that()`, a condition after `.should()` — mirroring the
 * dual-use methods in the TS dialect (plan 0041).
 */
export class DocsRuleBuilder extends CorpusRuleBuilder<MdDocument> {
  constructor(corpus: Corpus) {
    super(corpus)
    recordBuilder(this, 'docs', nativePassed([corpus]))
  } // ADR-025 clause 2: a builder records its plan as it is made

  /** Filter to documents whose repo-relative path matches the folder glob. */
  resideInFolder(_glob: string): this {
    return this.copy()
  }

  /** Filter to documents whose repo-relative path matches the file glob. */
  resideInFile(_glob: string): this {
    return this.copy()
  }

  /** Filter to documents whose file name matches the pattern. */
  haveNameMatching(_re: RegExp): this {
    return this.copy()
  }

  /**
   * Dual-use: predicate after `.that()`, condition after `.should()`. With `depth` (plan 0496), only
   * a heading at that level counts, a heading of the name at another level is named in the finding,
   * and the name is scanned for a heading this rule cannot read (`SectionRuleBuilder`'s scan). With
   * `satisfying` (plan 0582), at least one section of the name must satisfy a section predicate, such
   * as `sectionsWithCodePointer()`: one finding per document, at the first such section, naming
   * every one; a section the predicate cannot judge is reported at its own line (ADR-021).
   */
  haveSection(_name: string | RegExp, _options: HaveSectionOptions = {}): this {
    refusedAtCall(this, 'haveSection', [_name, _options])
    return this.copy()
  }

  /**
   * Dual-use (plan 0469): after `.that()`, select the documents whose labelled value resolves (and,
   * with `oneOf`, is allowed); after `.should()`, assert every selected document has it. The value is
   * read as `fields()` reads it, and resolved in one place: structured forms beat plain prose, two
   * structured values conflict. Every cause that makes a value unreadable is reported in either
   * position: as a selector, such a document is undecided (ADR-021), neither selected nor dropped,
   * and `.select()` over it refuses. A readable value outside `oneOf` is, as a selector, the filter
   * doing its job: pair the rule with `fields(...).resolveAgainst(...)` to catch a misspelling.
   */
  haveField(_spec: HaveFieldOptions): this {
    refusedAtCall(this, 'haveField', [_spec])
    return this.copy()
  }

  /**
   * Dual-use (plan 0522): the document's title is its first heading, at depth 1, matching `name`
   * when given (a string exactly, or a `RegExp`). After `.should()` a document with no heading, a
   * first heading at another depth, or a title that does not match is a finding naming which.
   */
  haveTitle(_name?: string | RegExp): this {
    return this.copy()
  }

  /** Assert each matched document contains a GFM table with the required columns. */
  haveTable(_opts: HaveTableOptions): this {
    return this.copy()
  }

  /**
   * Assert no two matched documents share `key`'s value (plan 0459). Every member of a group is a
   * finding at its own line 1, naming the others; `what` names the value in the message. Exact match:
   * normalise in `key`. Remove a document without a value with `.that()` first.
   */
  beUniqueBy(_key: (d: MdDocument) => string, _what: string): this {
    return this.copy()
  }

  /**
   * Plan 0495 (proposal 017, block 5): each document's value and the folder it sits in say the same
   * thing. `groups` bind values to folders, one group may bind `'rest'`, and the values are a closed
   * set within the bound folders: a value no group names, in a folder a group binds, is reported. A
   * document in no group's folders whose value is in no group is not judged; add a `'rest'` group to
   * close the set everywhere. `direction` is the kernel's: left is the value, right is the folder.
   * The value is read as `fields()` reads it and resolved as `haveField` resolves it, so a value that
   * cannot be read is reported, never judged by its first occurrence. An agreement that selected
   * documents and judged none is its own finding.
   */
  agreeWithFolder(_options: AgreeWithFolderOptions): this {
    return this.copy()
  }

  /**
   * Plan 0556 (proposal 017, block 16): a value read out of each document's own path and the same
   * value read out of its title agree, such as a record's number in its file name and in its H1. Each
   * pattern's named group `value` is the value (a pattern without one is refused here); a value that
   * is not there, or is empty, is never a value, so two sides that read nothing do not agree. A
   * document whose path, title, or title's value cannot be read is its own finding; a pattern that
   * reads nothing across the selection is one finding, not one per document. Compared as exact
   * strings unless `normalize` is given, which applies to both.
   */
  agreeWithPath(_options: AgreeWithPathOptions): this {
    refusedAtCall(this, 'agreeWithPath', [_options])
    return this.copy()
  }
}
nativeSteps(DocsRuleBuilder)

/** Entry point: build rules over the corpus's markdown documents. */
export function docs(corpus: Corpus): DocsRuleBuilder {
  return new DocsRuleBuilder(corpus)
}
