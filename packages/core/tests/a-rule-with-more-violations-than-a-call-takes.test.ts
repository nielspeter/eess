/**
 * A rule may report more violations than one function call takes arguments (eess bug 0667's audit,
 * finding 6117). V8 caps a call's arguments by the stack: on Node 24.22.0 `[].push(...a)` throws
 * `RangeError: Maximum call stack size exceeded` from about 116,000 to 125,000 elements, the fewer
 * the deeper the call. The host's code that appends a rule's violations appended them with such a
 * spread, so a rule with more violations than that crashed the run where it should report them.
 * Each path below carries `MANY` violations of one rule, past the limit with room to spare.
 *
 * Each test has a budget of 30 s, past vitest's 5 s: the engine takes about 5 µs a violation where
 * stock 8595143 took 0.3 µs (finding 6184), so one rule of `MANY` is judged in about 1 s on a
 * 12-thread desktop (1.5 to 1.8 s before 6184's first fix, 2.2 to 2.8 s then on a CI runner); the
 * last test judges two, 2.3 s on the desktop, which on a runner leaves too little of vitest's 5 s.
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
  }, 30_000)

  it("a builder's own collected violations are all reported", () => {
    const found = new CollectsMany(project).should().satisfy(reportsMany).violations()
    expect(found).toHaveLength(MANY)
  }, 30_000)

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
  }, 30_000)
})
