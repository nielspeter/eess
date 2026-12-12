import { notJudgedByTheEngine, notPlanned } from '../core/native-hooks.js'
import { nativeSteps } from '@nielspeter/eess/internal'
import type { RuleDescription } from '@nielspeter/eess'
import type { CollectResult } from '../core/terminal-builder.js'
import type { CompilerOptions } from 'ts-morph'
import type { ArchProject } from '../core/project.js'
import { TerminalBuilder } from '../core/terminal-builder.js'

/**
 * Asserts that a project's resolved TypeScript compiler options match a
 * user-supplied spec. A non-iterating rule (one project → one options object),
 * so it extends {@link TerminalBuilder} like the smell detectors rather than the
 * element-builder DSL. One violation is emitted per mismatched flag; the flag
 * name is the violation `element`, so `.excluding('strictNullChecks')` filters
 * by flag.
 */
export class TsconfigBuilder extends TerminalBuilder {
  private _requirements: Partial<CompilerOptions> = {}

  constructor(private readonly project: ArchProject) {
    super()
  }

  /**
   * Merge a partial compiler-options spec into the requirements for this rule.
   * Each present key must equal the project's resolved value (strict-family
   * flags are resolved through `strict: true` the way tsc resolves them).
   * Multiple `.requires()` calls merge additively; later keys win on conflict.
   *
   * Copy-on-write (bug 0016): a held `tsconfig(p)` is not edited by this call.
   * No `copy()` override is needed because the merge builds a fresh object
   * rather than mutating the inherited reference.
   */
  requires(spec: Partial<CompilerOptions>): this {
    const next = this.copy()
    next._requirements = { ...this._requirements, ...spec }
    return next
  }

  /**
   * Whether this rule states an assertion at all — the assertion gate's question.
   *
   * True once a requirement has been declared; `tsconfig()` with none asserts nothing.
   *
   * Overrides the `TerminalBuilder` default (`true`), whose JSDoc carries the
   * contract and the reason this is public rather than protected.
   */
  override assertsSomething(): boolean {
    return notPlanned('TsconfigBuilder.assertsSomething()')
  }

  /**
   * The remedy for this builder's assertion-less state, as one string.
   *
   * One channel, so `diagnose()`'s advice and the finding's own message cannot
   * disagree. Overrides `TerminalBuilder`'s generic text with wording specific to
   * what this builder is missing.
   */
  override assertionAdvice(): string {
    return notPlanned('TsconfigBuilder.assertionAdvice()')
  }

  /** Named by id or the fixed rule description, not 'unnamed' (plan 0070 §4). */
  override describeRule(): RuleDescription {
    return notPlanned('TsconfigBuilder.describeRule()')
  }

  /**
   * Requirements this rule declared — plan 0098.
   *
   * This family examines a CONFIG, not a corpus, so its unit is not a subject
   * count. Zero means `.require({})`: a tsconfig rule that asserts nothing,
   * which is this family's shape of the vacuity every other family expresses as
   * an empty selection.
   */
  examinedUnits(): number {
    return notPlanned('TsconfigBuilder.examinedUnits()')
  }

  protected collectViolations(): CollectResult {
    return notJudgedByTheEngine('TsconfigBuilder.collectViolations()')
  }
}
nativeSteps(TsconfigBuilder)
