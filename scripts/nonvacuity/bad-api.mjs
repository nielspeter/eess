#!/usr/bin/env node
/**
 * Non-vacuity for `check:api` (plan 0686, task 76): each way the gate can fail, planted in the texts it
 * reads (`apiFindings`'s overlay), with no file of the tree touched, and reported by its rule id and
 * what it says.
 *
 * - a builder method, in TypeScript, that no description holds; a description edited by hand; one that is
 *   not there;
 * - what the extractor cannot read: a builder class with its `nativeSteps()` taken out, a call recorded
 *   under a name no export carries, and a parameter whose type none of eess's words says;
 * - a method of a generated builder edited by hand;
 * - a dialect a host has no builders for with no record saying when, and a record of one it has.
 *
 * Run one scenario by name (`node bad-api.mjs api/builder-method-undescribed`) or all.
 *
 * Exit codes (consumed by scripts/check-nonvacuity.mjs):
 *   1 = every chosen scenario was red as expected — OK
 *   0 = a scenario stayed green, or was red for another reason — the check is vacuous
 *   2 = unexpected THROW only, never a behavioural result
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { NOT_YET, apiFindings } from '../check-api.mjs'
import { ROOT } from '../api/recorders.mjs'

const NAME = 'bad-api'
const DOCS = 'packages/md/src/builders/docs.ts'
const DESCRIPTION = 'native/api/eess-md.json'
const BUILDER = 'packages/py/src/eess_py/_builder.py'

/** The overlay that holds `file` with `from` written as `to`; a pattern that matches nothing is no defect. */
function edited(file, from, to) {
  const path = join(ROOT, file)
  const text = readFileSync(path, 'utf8')
  if (text.split(from).length !== 2) throw new Error(`${NAME}: ${file} does not hold ${from} once`)
  return new Map([[path, text.replace(from, to)]])
}

/** Each scenario: what is planted, and the finding it must give (`[rule id, a word of its message]`). */
const SCENARIOS = {
  'api/builder-method-undescribed': () => [
    edited(DOCS, '  /** Assert each matched document contains', '  havePlanted(_name: string): this {\n    return this.copy()\n  }\n\n  /** Assert each matched document contains'),
    'api/description-differs',
    `DocsRuleBuilder.havePlanted() is in the TypeScript and not in ${DESCRIPTION}`,
  ],
  'api/description-edited': () => [
    edited(DESCRIPTION, '"name": "haveTitle",\n     "doc": "Dual-use', '"name": "haveTitle",\n     "doc": "Edited'),
    'api/description-differs',
    `DocsRuleBuilder.haveTitle() is not as ${DESCRIPTION} describes it`,
  ],
  'api/description-missing': () => [
    new Map([[join(ROOT, DESCRIPTION), null]]),
    'api/description-differs',
    'eess-md has no description',
  ],
  'api/step-class-unrecorded': () => [
    edited(DOCS, 'nativeSteps(DocsRuleBuilder)', ''),
    'api/not-read',
    'DocsRuleBuilder extends a step class and is not declared one',
  ],
  'api/recorded-and-not-exported': () => [
    edited(DOCS, 'nativeSteps(DocsRuleBuilder)', "nativeSteps(DocsRuleBuilder)\nexport function planted(): unknown {\n  return nativeCalled('planted', '@nielspeter/eess-md', [], () => ({}))\n}\nimport { nativeCalled } from '@nielspeter/eess/internal'\n"),
    'api/not-read',
    'planted is recorded here and no export of eess-md carries it',
  ],
  'api/type-without-a-word': () => [
    edited(DOCS, '  /** Assert each matched document contains', '  havePlanted(_when: Date): this {\n    return this.copy()\n  }\n\n  /** Assert each matched document contains'),
    'api/not-read',
    'no word of the vocabulary for Date:',
  ],
  'api/generated-method-edited': () => [
    edited(BUILDER, 'return self._step("areMethods")', 'return self._step("areAsync")'),
    'api/builder-differs',
    `${BUILDER} is not what its description gives`,
  ],
  'api/host-without-a-dialect': () => [
    new Map(),
    'api/host-without-a-dialect',
    'Python eess-md: the host has no generated builders',
    new Map([...NOT_YET].filter(([key]) => key !== 'Python eess-md')),
  ],
  'api/not-yet-stale': () => [
    new Map(),
    'api/not-yet-stale',
    'NOT_YET names Python eess-py, which is there now',
    new Map([...NOT_YET, ['Python eess-py', 'nothing']]),
  ],
}

const chosen = process.argv.length > 2 ? process.argv.slice(2) : Object.keys(SCENARIOS)
try {
  for (const id of chosen) {
    if (!Object.hasOwn(SCENARIOS, id)) throw new Error(`no scenario ${id}`)
    const [overlay, ruleId, says, notYet] = SCENARIOS[id]()
    const { findings } = apiFindings(overlay, notYet)
    const found = findings.find((f) => f.ruleId === ruleId && f.message.includes(says))
    if (!found) {
      console.error(`${NAME}: ${id} stayed green, or was red for another reason: ${JSON.stringify(findings)}`)
      process.exit(0)
    }
    if (!found.file || !found.suggestion) {
      console.error(`${NAME}: ${id} names no file or no fix`)
      process.exit(0)
    }
    console.error(`${NAME}: ${id} reported (${String(findings.length)} finding(s)): ${found.message}`)
  }
} catch (error) {
  console.error(`${NAME}: unexpected: ${error instanceof Error ? error.stack : String(error)}`)
  process.exit(2)
}
process.exit(1)
