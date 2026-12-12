import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join, relative, resolve } from 'node:path'
import { formatViolationsJson, parseExclusionComments } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import { workspace } from '@nielspeter/eess-ts'
import { recommended } from '@nielspeter/eess-ts/presets'

/**
 * Bug 0177: every waiver in `packages/*\/src` suppresses something.
 *
 * A `// eess-exclude` whose finding is gone still scans, still names a rule, and still reads as
 * "there is an exception here": dead weight that lies about the code. Only the run's suppression
 * list can tell a load-bearing waiver from a dead one. eess-ts's suite checked this for one rule id
 * (`adr005/no-as-cast-module`, in its `arch-rules.test.ts`) until the native cutover moved that test
 * to a recorded case of the kernel's function, which reads no waiver of this repository. This is the
 * live check again, over every waiver of every package and every rule id it names.
 *
 * **How.** Every waiver is read by the kernel's own parser (`parseExclusionComments`, one entry per
 * rule id a directive names). Each rule a waiver names is found among the rules this repository's
 * gates run over `packages/*\/src` (`SOURCES`) and run once, here, as those gates build it; the
 * kernel records what each waiver removed, and `formatViolationsJson` reports it (`commentSuppressed`,
 * the same list `eess-ts check --format json` prints). A waiver suppresses nothing when its rule id
 * is run by no gate below, or when its file has fewer suppressions of that id than waivers of it.
 *
 * **What it cannot see.** A suppression names its file, not its line, so two single-line waivers of
 * one id in one file are told apart only by count: if one finding is waived twice and another not at
 * all, the count still holds. A waiver for a rule of a gate not in `SOURCES` (`check:guardrails`'
 * `agentGuardrails`, say) is reported as suppressing nothing: add the gate's rules to `SOURCES`.
 */

const ROOT = resolve(import.meta.dirname, '../..')

/** The rule files the gates run over the packages' source: `check:arch`, `check:family`, `check:spec`. */
const RULE_FILES = ['arch.rules.ts', 'arch.internal.rules.ts', 'family.rules.ts', 'spec.rules.ts']

/** `check:baseline`'s preset, as `scripts/check-baseline.mjs` builds it. */
const presetRules = () =>
  recommended(
    workspace(
      ['core', 'ts', 'mermaid', 'md', 'gherkin', 'crossvalidate'].map((pkg) =>
        join(ROOT, 'packages', pkg, 'tsconfig.build.json'),
      ),
    ),
    { include: '**/packages/*/src/**', report: 'builders' },
  )

const SOURCE_EXTENSIONS = /\.(?:ts|tsx|mts|cts)$/

function sourceFiles(dir) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sourceFiles(path)
    return SOURCE_EXTENSIONS.test(entry.name) ? [path] : []
  })
}

/** Every waiver in `packages/*\/src`: `{ ruleId, file, line }`, one per rule id a directive names. */
function waivers() {
  const packages = readdirSync(join(ROOT, 'packages'), { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => join(ROOT, 'packages', entry.name, 'src'))
  return packages
    .flatMap((src) => {
      try {
        return sourceFiles(src)
      } catch {
        return []
      }
    })
    .flatMap((file) => parseExclusionComments(readFileSync(file, 'utf8'), file).exclusions)
    .map(({ ruleId, file, line }) => ({ ruleId, file, line }))
}

/**
 * The waivers that suppress nothing: those whose rule id no gate runs (`ran` lacks it), and, per file
 * and rule id, every waiver past the number of findings the run suppressed there.
 */
export function unsuppressing(all, suppressed, ran) {
  const key = (ruleId, file) => `${ruleId}\u0000${file}`
  const removed = new Map()
  for (const s of suppressed)
    removed.set(key(s.ruleId, s.file), (removed.get(key(s.ruleId, s.file)) ?? 0) + 1)
  const byKey = new Map()
  for (const w of all)
    byKey.set(key(w.ruleId, w.file), [...(byKey.get(key(w.ruleId, w.file)) ?? []), w])
  const dead = []
  for (const [k, group] of byKey) {
    const ruleId = group[0].ruleId
    if (!ran.has(ruleId)) {
      dead.push(...group.map((w) => ({ ...w, why: 'no gate runs a rule with this id' })))
      continue
    }
    const n = removed.get(k) ?? 0
    if (n < group.length) {
      dead.push({
        ...group[0],
        line: group.map((w) => w.line).join(', '),
        why: `${group.length} waiver(s) of this id in this file, ${n} finding(s) suppressed`,
      })
    }
  }
  return dead
}

test('every waiver in packages/*/src suppresses a finding of the rule it names', async (t) => {
  const all = waivers()
  const named = new Set(all.map((w) => w.ruleId))
  const rules = []
  for (const file of RULE_FILES) {
    const { default: list } = await import(join(ROOT, file))
    rules.push(...list)
  }
  rules.push(...presetRules())
  const toRun = rules.filter((rule) => named.has(rule.describeRule().id))

  resetCommentSuppression()
  for (const rule of toRun) rule.violations()
  const suppressed = JSON.parse(formatViolationsJson([])).commentSuppressed
  resetCommentSuppression()

  // Non-vacuity: the scan found the waivers and the run removed findings with them.
  assert.ok(all.length > 0, 'no waiver found under packages/*/src: the scan reads nothing')
  assert.ok(suppressed.length > 0, 'the rules ran and suppressed nothing: the run reads no waiver')

  t.diagnostic(
    `${all.length} waiver(s) (one per rule id) in ${new Set(all.map((w) => w.file)).size} file(s), ` +
      `${named.size} rule id(s), ${toRun.length} rule(s) run, ${suppressed.length} finding(s) suppressed`,
  )
  const dead = unsuppressing(all, suppressed, new Set(toRun.map((rule) => rule.describeRule().id)))
  assert.deepEqual(
    dead.map((w) => `${relative(ROOT, w.file)}:${w.line} ${w.ruleId}: ${w.why}`),
    [],
    'a waiver that suppresses nothing: delete it (or the rule id it names), or say why it must stay',
  )
})

test('CONTROL: a planted waiver that suppresses nothing is named, and a load-bearing one is not', () => {
  const live = { ruleId: 'eess/a', file: '/x/live.ts', line: 3 }
  const planted = { ruleId: 'eess/a', file: '/x/planted.ts', line: 9 }
  const unknown = { ruleId: 'eess/gone', file: '/x/live.ts', line: 5 }
  const twice = [
    { ruleId: 'eess/a', file: '/x/twice.ts', line: 1 },
    { ruleId: 'eess/a', file: '/x/twice.ts', line: 7 },
  ]
  const suppressed = [
    { ruleId: 'eess/a', file: '/x/live.ts' },
    { ruleId: 'eess/a', file: '/x/twice.ts' },
  ]
  const dead = unsuppressing([live, planted, unknown, ...twice], suppressed, new Set(['eess/a']))
  assert.deepEqual(
    dead.map((w) => `${w.file}:${w.line}`),
    ['/x/planted.ts:9', '/x/live.ts:5', '/x/twice.ts:1, 7'],
  )
})
