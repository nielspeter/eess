#!/usr/bin/env node
/**
 * NON-VACUITY FIXTURE — bug 0233: an exclusion that suppresses every violation a
 * rule produced is a configuration finding, not a silence.
 *
 * A real rule over a committed fixture source (eess-ts's own `tests/fixtures/poc`,
 * whose one abstract class makes `notExist()` over `areAbstract()` find one
 * violation), with `.excluding(/.*\/)` appended, judged by the engine as a rule
 * file's rule is. The finding is asserted by its identity: the rule's id and the
 * finding's own words, never by an exit code alone (bug 0109). The control, the
 * same rule declaring `.expectAllExcluded()`, must be green: a fixture that reds
 * on both would prove only that the rule broke.
 *
 * Exit codes (consumed by scripts/check-nonvacuity.mjs):
 *   1 = the finding fired, named, and the declared control is green — OK
 *   0 = silent: the catch-all exclusion turned the rule off — the gate is vacuous
 *   2 = the fixture's own premise broke, not the gate proven
 */
import { join } from 'node:path'
import { classes, project } from '@nielspeter/eess-ts'

const SENTINEL = 'bad-all-excluded:'
const ID = 'nonvacuity/all-excluded'
const SAID = 'suppressed every one of them'
let found
let declared
try {
  const p = project(join('packages', 'ts', 'tests', 'fixtures', 'poc', 'tsconfig.json'))
  const rule = () => classes(p).that().areAbstract().should().notExist().excluding(/.*/)
  if (classes(p).that().areAbstract().should().notExist().violations().length === 0) {
    console.log(`${SENTINEL} the fixture has no abstract class to exclude — premise broken`)
    process.exit(2)
  }
  found = rule().rule({ id: ID }).violations()
  declared = rule().expectAllExcluded().rule({ id: ID }).violations()
} catch (err) {
  console.log(`${SENTINEL} unexpected error — ${String(err)}`)
  process.exit(2)
}
if (declared.length !== 0) {
  console.log(`${SENTINEL} the control declaring .expectAllExcluded() is red — premise broken`)
  process.exit(2)
}
const named = found.filter(
  (v) => v.ruleId === ID && v.bypassFilters === true && String(v.message).includes(SAID),
)
if (named.length !== 1) {
  console.log(`${SENTINEL} a catch-all exclusion turned the rule off and nothing said so — vacuous`)
  process.exit(0)
}
console.log(`${SENTINEL} ${ID} — the exclusion that suppressed every violation is a finding`)
process.exit(1)
