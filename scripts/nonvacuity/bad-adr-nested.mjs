#!/usr/bin/env node
/**
 * NON-VACUITY FIXTURE — bug 0292: a table in a blockquote reaches the document model. adrEnforcement()
 * runs over scripts/nonvacuity/bad-adr-nested/**, whose only ADR (998-quoted.md) holds its Enforcement
 * table in a blockquote and declares tier 9. Expected: `adr/valid-tiers` reports that row. Before the
 * fix the table was read by nothing (`adr/enforcement-declared` said the ADR had none).
 *
 * Exit codes (consumed by scripts/check-nonvacuity.mjs):
 *   1 = the quoted row's invalid tier is reported (gate correctly failed) — OK
 *   0 = not reported (the gate is vacuous for a nested table — the harness treats this as fail)
 *   2 = unexpected error — the harness treats this as fail
 */
import { corpus } from '@nielspeter/eess-md'
import { adrEnforcement } from '@nielspeter/eess-md/rules/adr'

const ROOT = 'scripts/nonvacuity/bad-adr-nested/**'
let violations
try {
  const c = corpus({ roots: [ROOT] })
  violations = adrEnforcement(c, { dir: ROOT, report: 'return' })
} catch (err) {
  console.error(`bad-adr-nested: unexpected error — ${String(err)}`)
  process.exit(2)
}

const tiers = violations.filter((v) => v.ruleId === 'adr/valid-tiers')
if (tiers.length > 0) {
  console.error(`bad-adr-nested: the quoted table's row reported — ${tiers.length} adr/valid-tiers violation(s)`)
  for (const v of tiers) console.error(`  x nested-table: ${v.message.split('\n')[0]}`)
  process.exit(1)
}
console.error(
  `bad-adr-nested: NO adr/valid-tiers violation — the quoted table is read by nothing ` +
    `(${[...new Set(violations.map((v) => v.ruleId))].join(', ') || 'no violation'})`,
)
process.exit(0)
