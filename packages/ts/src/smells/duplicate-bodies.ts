import { notJudgedByTheEngine, notPlanned } from '../core/native-hooks.js'
import { nativeSteps } from '@nielspeter/eess/internal'
import type { RuleDescription } from '@nielspeter/eess'
import { SmellBuilder } from './smell-builder.js'
import type { ArchViolation } from '@nielspeter/eess'
import type { ArchProject } from '../core/project.js'
import type { ArchFunction } from '../models/arch-function.js'

export class DuplicateBodiesBuilder extends SmellBuilder {
  private _minSimilarity = 0.85
  private _minDistinctVocabulary = 8

  constructor(project: ArchProject) {
    super(project)
  }

  /** Set the AST similarity threshold. Default: 0.85. */
  withMinSimilarity(threshold: number): this {
    const next = this.copy()
    next._minSimilarity = threshold
    return next
  }

  /**
   * Minimum count of distinct identifier/literal text either body must carry
   * before a pair is even compared — not raw line count, and not similarity.
   * Two bodies can share a syntactic shape for no reason other than the shape
   * being mandated (a wither, a getter, a boilerplate skeleton); below this
   * threshold a "match" carries no information about what the code actually
   * does. Default: 8 — see plan 0103's Phase 0 triage for how it was chosen.
   * Tune down for a codebase with terser naming than this default assumes;
   * tune up if short, low-vocabulary bodies keep surfacing as noise.
   */
  minDistinctVocabulary(n: number): this {
    const next = this.copy()
    next._minDistinctVocabulary = n
    return next
  }

  /**
   * Named by id or by what the detector checks — the inherited version returns
   * the sentinel `'unnamed'`, and `inconsistent-siblings.ts` already carries this
   * override for that reason.
   *
   * It became load-bearing in plan 0099: the floor makes an over-filtered
   * detector FAIL, and `dedupeConfigFindings` keyed on `(file, ruleId ?? rule,
   * element)` alone until bug 0782. With `file: ''` and `'unnamed'` in both other slots, three
   * genuinely different detectors — different similarity, different
   * `ignorePaths` — collapsed into one finding claiming they were "one option"
   * and "one edit". Two were silently discarded and the survivor said
   * `Rule: unnamed`.
   */
  override describeRule(): RuleDescription {
    return notPlanned('DuplicateBodiesBuilder.describeRule()')
  }

  protected detect(): ArchViolation[] {
    return notJudgedByTheEngine('DuplicateBodiesBuilder.detect()')
  }

  protected describe(): string {
    const scope = this._folders.length > 0 ? this._folders.join(', ') : 'all files'
    // EVERY narrowing that distinguishes two instances, not just similarity.
    //
    // This is the `Rule:` line a reader sees, and since plan 0099 it is also the
    // dedupe identity for a detector with no `.rule({ id })`. Rendering only
    // folders and similarity meant three detectors differing in `minLines` shared
    // one key: measured, 3 findings collapsed to 1 claiming they were "one edit",
    // and fixing the surviving threshold left the other two dead and green.
    const filters = [
      `minLines >= ${String(this._minLines)}`,
      `minDistinctVocabulary >= ${String(this._minDistinctVocabulary)}`,
    ]
    if (this._ignorePaths.length > 0) filters.push(`ignoring ${this._ignorePaths.join(', ')}`)
    if (this._ignoreTests) filters.push('ignoring tests')
    return (
      `No duplicate function bodies in ${scope} ` +
      `(similarity >= ${String(this._minSimilarity)}, ${filters.join(', ')})`
    )
  }

  /** Collect all functions matching folder/path/test filters. */
  /**
   * Bodies entering pairwise comparison — plan 0096, and the ONE method both
   * readers call.
   *
   * The seam is AFTER `minLines` and the path filters: a project can load 300
   * files while every body sits under the threshold, and the count that notices
   * has to be taken where the comparison receives its input, not where the files
   * were read.
   *
   * No fingerprinting to count. `meetsMinLines` already returns false for a
   * bodyless function, so `fingerprintAll(xs).length === xs.length` **always** —
   * fingerprinting to answer "is it zero" is a full AST pass of dead work on
   * what becomes the hot path of every consumer's `diagnose()` call.
   */
  private selected(): ArchFunction[] {
    return notJudgedByTheEngine('DuplicateBodiesBuilder.selected()')
  }

  /** Units this detector examined — plan 0096. */
  examinedUnits(): number {
    return notPlanned('DuplicateBodiesBuilder.examinedUnits()')
  }
}
nativeSteps(DuplicateBodiesBuilder)
