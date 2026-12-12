/**
 * Why a cardinality rule's selector cannot be trusted to have selected nothing
 * (bug 0460): a dialect's answer to `TerminalBuilder.cardinalitySelectorFault()`.
 */
export interface SelectorFault {
  /** The selector site, as written: `resideInFolder("/guides/**")`. */
  readonly origin: string
  /** One sentence, from the dialect: why the site can never select what it names. */
  readonly cause: string
  /** The dialect's remedy for this cause: the finding's `Fix:` line. */
  readonly remedy: string
}
