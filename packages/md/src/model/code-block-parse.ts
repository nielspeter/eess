import type { MdCodeBlock, MdDocument } from './document.js'

/**
 * Plan 0412: a code block parses with the parser the caller names.
 *
 * eess-md owns the loop and the evidence; the caller names the parser. eess-md never loads one
 * itself, because the one with a consumer (Mermaid's) needs a DOM and a worker, and owning a grammar
 * per language would put a second authority beside the real one.
 */

/** What a parser says about one block. Never inferred: a parser that cannot tell says so. */
export type CodeBlockVerdict =
  | { readonly outcome: 'valid' }
  | {
      readonly outcome: 'invalid'
      readonly message: string
      /** 1-based, counted from the block's first body line; `null` when the parser cannot tell. */
      readonly line: number | null
      readonly remedy: string
    }
  | { readonly outcome: 'unrecognised'; readonly message: string; readonly remedy: string }

/** A block the parser must reject, with the outcome it must give. */
export interface CodeBlockCanary {
  readonly text: string
  readonly expect: 'invalid' | 'unrecognised'
}

/** A parser, named. eess-md never loads one itself. */
export interface CodeBlockParser {
  readonly name: string
  readonly version: string
  /** At least one. eess-md parses them in the same batch and checks their verdicts. */
  readonly canaries: readonly CodeBlockCanary[]
  /**
   * One `CodeBlockVerdict` per text, in order. May be synchronous. Must stop when `signal` aborts.
   *
   * Typed `unknown` on purpose: a parser is code eess-md does not own (a JavaScript parser, a
   * worker's message), so eess-md checks the shape of every verdict it is handed and reports one
   * that is not a verdict as the instrument. It never reads one as `valid`.
   *
   * `texts` holds the canaries first, in declared order, then the blocks in document order.
   *
   * A parser that knows why it failed rejects with an error carrying `remedy: string` and
   * `blockIndex: number | null` (an index into `texts`). eess-md reads both by shape.
   *
   * `signal` is aborted only when the budget runs out. A parser that holds a resource (a worker,
   * a process) releases it itself once it has answered.
   */
  parse(
    texts: readonly string[],
    options: { readonly signal: AbortSignal; readonly budgetMs: number },
  ): readonly unknown[] | PromiseLike<readonly unknown[]>
}

/** The time a parse may take: a start-up allowance plus an allowance per text. */
export interface CodeBlockBudget {
  readonly startUpMs?: number
  readonly perBlockMs?: number
}

/**
 * The defaults, decided when plan 0412 was frozen: about 25× a worker's measured cold start and 16×
 * its measured cost per block. A budget is a hang detector, not a performance gate.
 */
export const DEFAULT_CODE_BLOCK_BUDGET: Readonly<Required<CodeBlockBudget>> = Object.freeze({
  startUpMs: 10_000,
  perBlockMs: 250,
})

export interface ParseCodeBlocksOptions {
  /** The info-string language, matched exactly: `mermaid` does not read a `Mermaid` block. */
  readonly language: string
  readonly parser: CodeBlockParser
  readonly budget?: CodeBlockBudget
}

/** One block of the language, with the verdict its parser gave. `null` only beside a `failure`. */
export interface ParsedCodeBlock {
  readonly doc: MdDocument
  readonly block: MdCodeBlock
  readonly verdict: CodeBlockVerdict | null
}

/** Why the parser could not answer for the batch: the instrument, not any block. */
export interface CodeBlockInstrumentFailure {
  readonly cause: string
  readonly remedy: string
}

/** The facts a rule reads. Built only by `parseCodeBlocks`; `codeBlocks()` refuses any other. */
export interface ParsedCodeBlocks {
  readonly language: string
  readonly parser: { readonly name: string; readonly version: string }
  readonly blocks: readonly ParsedCodeBlock[]
  readonly failure: CodeBlockInstrumentFailure | null
  readonly documentsLoaded: number
  /** Every document the corpus loaded, a block of the language or not (plan 0457). */
  readonly documents: readonly MdDocument[]
  /**
   * "N mermaid blocks parsed with mermaid 11.17.2". When the parser failed, it says so and gives the
   * cause: no block was checked.
   */
  summary(): string
}
