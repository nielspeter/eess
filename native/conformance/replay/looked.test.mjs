// What a replay takes out of a run's report, and what it leaves: `node --test native/conformance/replay/looked.test.mjs`, in the
// job `host-replays (rule-files)`, before the replay; the job `host-replays (host)` takes it out of eess-mermaid's.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { withoutLooked, withoutLookedOfEach } from './looked.mjs'

const written = (report) => `${JSON.stringify(report, null, 2)}\n`
const looked = { rule: 'that are here should not exist', ruleId: 'no/x', examined: 2, of: 4, unit: 'modules', project: 'tsconfig.json' }
const declares = { rule: 'should not import from "old"', ruleId: 'no/old', examined: 4 }
const finding = { rule: 'that are here should not exist', ruleId: 'no/x', message: 'what each rule looked at' }
const other = { text: '2 rules declare missing: `src/old/**` (`no/old`)', warns: false }
const summary = { total: 1, errors: 1, warnings: 0, reason: null, examined: null }

const before = { summary, violations: [finding] }
const of = (text) => ({ text, warns: false })

test('a report is as it was before a run said how much each rule looked at', () => {
  for (const text of [
    '`no/x` looked at 2 of 4 modules',
    'what each rule looked at (1 other rule does not say): 2 of 4 modules: `no/x`',
    'the rules that looked at least, of 9: 2 of 4 modules: `no/x`',
    'every rule looked at everything: all 4 modules',
    'no rule looked at a part only: all 4 modules',
  ]) {
    const now = { summary, notes: [of(text)], violations: [finding], rules: [looked] }
    assert.equal(withoutLooked(written(now)), written(before))
  }
})

test('what was in it before is left, to be compared', () => {
  const missing = { declaredMissing: { 'src/old/**': 0 } }
  const now = {
    summary,
    notes: [of('what each rule looked at: 2 of 4 modules: `no/x`; all 4 modules: `no/old`'), other],
    violations: [finding],
    rules: [looked, { ...declares, of: 4, unit: 'modules', project: 'tsconfig.json', ...missing }],
  }
  const left = { summary, notes: [other], violations: [finding], rules: [{ ...declares, ...missing }] }
  assert.equal(withoutLooked(written(now)), written(left))
  // An entry that plan 1285 did not make, and a note that is another's, or that warns.
  const old = {
    summary,
    notes: [of('`no/y` looked at the clock'), { text: 'every rule looked at everything', warns: true }],
    violations: [],
    rules: [{ ...declares, ...missing }],
  }
  assert.equal(withoutLooked(written(old)), written(old))
})

test('what is no report as the kernel writes one is left whole', () => {
  const now = { summary, notes: [of('`no/x` looked at 2 of 4 modules')], violations: [], rules: [looked] }
  const texts = ['', 'Error: no such file\n', '[]\n', 'null\n', JSON.stringify(now), written(before), written({ rules: {} })]
  for (const text of texts) assert.equal(withoutLooked(text), text)
})

test('of a command that reports each rule as it comes, each report and the lines at its end', () => {
  const now = { summary, notes: [of('`no/x` looked at 2 of 4 modules')], violations: [finding], rules: [looked] }
  assert.equal(withoutLookedOfEach(written(now) + written(now)), written(before) + written(before))
  const line = '\n\u2713 eess-mermaid \u2014 2 rules across 1 file \u00b7 0 failing (<T>)\n'
  const lines = ['  what each rule looked at (1 other rule does not say):', '    1 of 3 diagram classes: `a`', '    all 3 diagram classes: `b`', '']
  assert.equal(withoutLookedOfEach(line + lines.join('\n')), line)
  assert.equal(withoutLookedOfEach(lines.join('\n')), '')
  assert.equal(withoutLookedOfEach(`${line}  \`d/abstract\` looked at 1 of 3 diagram classes\n`), line)
  // What stands before the end is left, and what is no such line.
  for (const text of [`${lines.join('\n')}${line}`, `${line}  2 warnings\n`, 'Error: no such file\n', '']) {
    assert.equal(withoutLookedOfEach(text), text)
  }
})
