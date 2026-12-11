/**
 * A rule may report more violations than one function call takes arguments (eess bug 0667's audit,
 * finding 6117). V8 caps a call's arguments by the stack: on Node 24.22.0 `[].push(...a)` throws
 * `RangeError: Maximum call stack size exceeded` from about 116,000 to 125,000 elements, the fewer
 * the deeper the call. The host's code that appends a rule's violations appended them with such a
 * spread, so a rule with more violations than that crashed the run where it should report them.
 * Each path below carries `MANY` violations of one rule, past the limit with room to spare.
 *
 * Each test has vitest's own budget of 5 s: since a rule's plain findings cross the seam as columns
 * (finding 6184), the first two take 0.15 to 0.26 s and the last, which judges two rules, 0.66 to
 * 0.99 s on a 12-thread desktop at load 10 to 12; a CI runner was 1.5 to 1.7 times slower.
 */
import { describe, expect, it } from 'vitest'
import {
  RuleBuilder,
  collectResult,
  collectViolations,
  isArchRuleError,
  type ArchViolation,
  type CollectResult,
  type Condition,
  type ConditionContext,
} from '@nielspeter/eess'

const MANY = 200_000

interface Widget {
  readonly name: string
}
interface WidgetProject {
  readonly widgets: readonly Widget[]
}

/** `MANY` distinct violations, each its own element, so no dedupe merges them. */
const many = (rule: string): ArchViolation[] =>
  Array.from({ length: MANY }, (_, i) => ({
    rule,
    element: `widget-${i}`,
    file: '',
    line: 0,
    message: `widget-${i} is one of many`,
  }))

/** A condition that reports `MANY` violations over any element. */
const reportsMany: Condition<Widget> = {
  description: 'report many',
  evaluate: (_elements: Widget[], context: ConditionContext): ArchViolation[] => many(context.rule),
}

class WidgetRules extends RuleBuilder<Widget, WidgetProject> {
  protected getElements(): Widget[] {
    return [...this.project.widgets]
  }
}

/** A builder that collects its own violations (the kernel's `collected` kind). */
class CollectsMany extends WidgetRules {
  protected override collectViolations(): CollectResult {
    return collectResult(many('collects many'), { examined: 1 })
  }
}

const project: WidgetProject = { widgets: [{ name: 'alpha' }] }

describe('a rule with more violations than a call takes arguments (bug 0667, finding 6117)', () => {
  it("a condition's violations are all reported", () => {
    const found = new WidgetRules(project).should().satisfy(reportsMany).violations()
    expect(found).toHaveLength(MANY)
    expect(found[MANY - 1]?.element).toBe(`widget-${MANY - 1}`)
  })

  it("a builder's own collected violations are all reported", () => {
    const found = new CollectsMany(project).should().satisfy(reportsMany).violations()
    expect(found).toHaveLength(MANY)
  })

  it('check() throws them all, and collectViolations() gathers them all', () => {
    const rule = new WidgetRules(project).should().satisfy(reportsMany)
    let thrown: unknown
    try {
      rule.check()
    } catch (error) {
      thrown = error
    }
    expect(isArchRuleError(thrown) && thrown.violations.length).toBe(MANY)
    expect(collectViolations(new WidgetRules(project).should().satisfy(reportsMany))).toHaveLength(
      MANY,
    )
  })
})
