import { ArchConfigError, RuleBuilder } from '@nielspeter/eess'
import { nativeSteps, nativeDecline, nativePassed } from '@nielspeter/eess/internal'
import type { ParsedCodeBlock, ParsedCodeBlocks } from '../model/code-block-parse.js'
import { isParsedCodeBlocks } from '../native-functions.js'
import { recordBuilder } from '../native-record.js' // one line: eess's line numbers stay

/** The instrument's identity: one constant, so several rules over one failed parse dedupe to one. */
export const CODE_BLOCK_PARSER_INSTRUMENT = 'eess-md: code-block parser'

/**
 * Rule builder over the blocks `parseCodeBlocks` parsed. Its elements are the parsed set, so a
 * predicate can only narrow what a parser saw, never select a block no parser saw.
 *
 * No rule surface here is async: the parse happens once in `parseCodeBlocks`, and this builder reads
 * its facts synchronously (plan 0412; an async `check()` would need an ADR).
 */
export class CodeBlockRuleBuilder extends RuleBuilder<ParsedCodeBlock, ParsedCodeBlocks> {
  constructor(parsed: ParsedCodeBlocks) {
    super(parsed)
    recordBuilder(this, 'codeBlocks', nativePassed([parsed])) // ADR-025 clause 2: a builder records its plan as it is made
    if (!isParsedCodeBlocks(parsed)) {
      throw new ArchConfigError(
        'codeBlocks',
        "codeBlocks() takes the object this copy of eess-md's parseCodeBlocks() returned. A " +
          'hand-built object would let any verdict through unchecked. If you built it with ' +
          'parseCodeBlocks, two copies of @nielspeter/eess-md are installed; dedupe them.',
      )
    }
  }

  /** A rule's blocks are the engine's (ADR-025 clause 4): never read in JavaScript. */
  protected getElements(): ParsedCodeBlock[] {
    return nativeDecline(
      'eess-md',
      'CodeBlockRuleBuilder',
      'rule-kind-not-ported',
      "CodeBlockRuleBuilder's elements are read by eess-md's engine from the rule's plan, never in JavaScript",
    )
  }

  /** Filter to blocks in documents whose repo-relative path matches the file glob. */
  resideInFile(_glob: string): this {
    return this.copy()
  }

  /** Filter to blocks in documents whose repo-relative path matches the folder glob. */
  resideInFolder(_glob: string): this {
    return this.copy()
  }

  /** The selection must be empty: each selected block is a finding, at its opening fence. */
  notExist(): this {
    return this.copy()
  }

  /** Assert every selected block parses: an `invalid` or `unrecognised` verdict is a finding. */
  parse(): this {
    return this.copy()
  }
}
nativeSteps(CodeBlockRuleBuilder)

/**
 * Entry point: rules over the code blocks one `parseCodeBlocks` call parsed.
 *
 * ```ts
 * const parsed = await parseCodeBlocks(corpus, { language: 'mermaid', parser })
 * codeBlocks(parsed).should().parse().check()
 * ```
 */
export function codeBlocks(parsed: ParsedCodeBlocks): CodeBlockRuleBuilder {
  return new CodeBlockRuleBuilder(parsed)
}
