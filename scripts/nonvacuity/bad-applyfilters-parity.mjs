#!/usr/bin/env node
/**
 * NON-VACUITY FIXTURE — the two doors to `applyFilters` must answer alike.
 *
 * `packages/core/src/execute-rule.ts` and `packages/ts/src/core/execute-rule.ts`
 * were independent implementations of the same function (plan 0188 lists
 * `execute-rule` among 27 duplicated modules). Bug 0255 is the fourth recorded
 * incident of a fix landing on one copy while nothing noticed — and the review
 * of its own fix found the SAME defect twice more: the ts copy missed both
 * diagnostics entirely, and then, once hand-ported, its "suppressed nothing"
 * wording had silently diverged from the kernel's.
 *
 * eess-ts's copy is gone: its terminal hands the rule's findings to the native
 * kernel, which filters them as the kernel's own `applyFilters` does. Two doors
 * remain, each handing the rule's context (its id, its reason, its sentence) its
 * own way: the kernel's `applyFilters`, and an eess-ts rule's `violations()`.
 * This runs identical scenarios through both — the eess-ts door as a rule written
 * outside eess-ts on its `TerminalBuilder`, whose findings, id, reason and sentence
 * are the scenario's — and compares what they print, so a door that hands the
 * context differently fails the build instead of waiting for a reviewer.
 *
 * **What it does and does not prove.** It compares stderr for the scenarios
 * below. Two copies could still differ in behaviour this fixture does not
 * exercise; every scenario added here narrows that. It is a floor, and a floor
 * that did not exist.
 *
 * Exit codes (consumed by scripts/check-nonvacuity.mjs):
 *   1 = the doors agree on every scenario — OK
 *   0 = they diverge, or one of them says nothing at all — the gate is vacuous
 *   2 = the fixture's own premise broke, not the gate proven
 */
import { mkdtempSync, writeFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { applyFilters as kernelApplyFilters } from '../../packages/core/dist/internal.js'
import { collectResult } from '../../packages/core/dist/index.js'
import { TerminalBuilder } from '../../packages/ts/dist/index.js'

const SENTINEL = 'bad-applyfilters-parity:'

/** A rule written outside eess-ts on its `TerminalBuilder`: the scenario's findings, named by its sentence. */
class GivenFindings extends TerminalBuilder {
  constructor(violations, describe) {
    super()
    this.given = violations
    this.sentence = describe
  }

  collectViolations() {
    return collectResult(this.given, { examined: this.given.length })
  }

  describeRule() {
    return { ...super.describeRule(), rule: this.sentence?.() ?? 'unnamed' }
  }
}

/** eess-ts's door: the rule's `violations()`, its id and reason set as a caller sets them. */
const tsApplyFilters = (violations, ctx) => {
  let rule = new GivenFindings(violations, ctx.describe)
  if (ctx.metadata !== undefined) rule = rule.rule(ctx.metadata)
  if (ctx.reason !== undefined) rule = rule.because(ctx.reason)
  rule.violations()
}
const dir = mkdtempSync(join(tmpdir(), 'eess-parity-'))

/** Run one scenario through one copy and capture what it writes to stderr. */
const capture = (fn, violations, ctx) => {
  const real = process.stderr.write.bind(process.stderr)
  let out = ''
  process.stderr.write = (chunk) => {
    out += String(chunk)
    return true
  }
  try {
    fn(violations, ctx)
  } finally {
    process.stderr.write = real
  }
  // Absolute paths differ per run; the message shape is what must agree.
  return out.split(dir).join('<dir>')
}

/**
 * Each scenario is [name, file contents, violation lines, ctx].
 *
 * Chosen to cover both diagnostics and the cases review found divergent or
 * untested: a working directive (must print nothing), a stale one, a
 * directive for another rule, and the id-less shapes.
 */
const SCENARIOS = [
  ['working directive prints nothing', ['<!-- eess-exclude demo/rule: works -->', 'x'], [2], { metadata: { id: 'demo/rule' } }],
  ['out-of-reach directive is reported', ['<!-- eess-exclude demo/rule: too far -->', 'gap', 'x'], [3], { metadata: { id: 'demo/rule' } }],
  ["another rule's directive is not this rule's problem", ['<!-- eess-exclude other/rule: theirs -->', 'x'], [2], { metadata: { id: 'demo/rule' } }],
  ['no rule id at all', ['<!-- eess-exclude demo/rule: reason -->', 'x'], [2], {}],
  ['no rule id, several directives in one file', ['<!-- eess-exclude a/one: r -->', 'y', '<!-- eess-exclude b/two: r -->', 'x'], [4], {}],
  ['no rule id, reason-free directive', ['<!-- eess-exclude demo/rule -->', 'x'], [2], {}],
  // Bug 0258: the reason names an otherwise-anonymous rule. A new branch needs a
  // new scenario or this gate does not reach it — the SCENARIOS list is the
  // whole of what parity compares.
  ['no rule id, but a .because() reason', ['<!-- eess-exclude a/one: r -->', 'x'], [2], { reason: 'no eval in handlers' }],
  ['no rule id, a reason that wraps', ['<!-- eess-exclude a/one: r -->', 'x'], [2], { reason: 'no eval\n   in handlers' }],
  // Bug 0258 round 2: the rule's own sentence outranks its reason. Both
  // scenarios are needed — one proves the description is used, the other proves
  // 'unnamed' is treated as absent so the reason takes over.
  ['no rule id, named by its own description', ['<!-- eess-exclude a/one: r -->', 'x'], [2], { describe: () => 'that extend Base should not import Legacy' }],
  ['no rule id, description and reason both present', ['<!-- eess-exclude a/one: r -->', 'x'], [2], { reason: 'no eval in handlers', describe: () => 'that extend Base should not import Legacy' }],
  ["no rule id, description is 'unnamed'", ['<!-- eess-exclude a/one: r -->', 'x'], [2], { reason: 'no eval in handlers', describe: () => 'unnamed' }],
]

let divergences = []
let sawOutput = false
try {
  for (const [name, lines, violationLines, ctx] of SCENARIOS) {
    const file = join(dir, `${name.replace(/[^a-z0-9]+/gi, '-')}.md`)
    writeFileSync(file, lines.join('\n'))
    const violations = () =>
      violationLines.map((line) => ({ rule: 'r', element: 'e', file, line, message: 'a finding' }))
    const fromKernel = capture(kernelApplyFilters, violations(), ctx)
    const fromTs = capture(tsApplyFilters, violations(), ctx)
    if (fromKernel !== '' || fromTs !== '') sawOutput = true
    if (fromKernel !== fromTs) {
      divergences.push(`  ${name}\n    kernel: ${JSON.stringify(fromKernel)}\n    ts    : ${JSON.stringify(fromTs)}`)
    }
  }
} catch (err) {
  console.log(`${SENTINEL} unexpected error — ${String(err)}`)
  process.exit(2)
} finally {
  rmSync(dir, { recursive: true, force: true })
}

// A run where NEITHER copy ever printed would "agree" vacuously — that is the
// shape this harness exists to refuse, so it is a failure, not a pass.
if (!sawOutput) {
  console.log(`${SENTINEL} neither door printed anything for any scenario — the comparison is vacuous`)
  process.exit(0)
}
if (divergences.length > 0) {
  console.log(`${SENTINEL} the two applyFilters doors diverge:\n${divergences.join('\n')}`)
  process.exit(0)
}
console.log(
  `${SENTINEL} engine/applyfilters-parity — ${String(SCENARIOS.length)} scenarios, both doors identical`,
)
process.exit(1)
