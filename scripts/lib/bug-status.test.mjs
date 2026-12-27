import { test } from 'node:test'
import assert from 'node:assert/strict'
import { lacking, leading, statusLine } from './bug-status.mjs'

// Made-up records: what the board (`scripts/bugs-board.mjs`) reads of one, and what it must not say.
const record = (...status) =>
  `# Bug 9001: made up\n\n## Status\n\n${status.join('\n')}\n\n## Symptom\n\n- **Severity:** not this one\n`

test('a struck value is dropped, not shown as the live one', () => {
  const text = record(
    '- **State:** Draft',
    '- **Severity:** ~~Low — nothing is wrong today~~ **Raised to Medium 2026-09-12: it is wrong.**',
    '- **Origin:** ~~inbound~~ self-found after all',
  )
  assert.equal(leading(statusLine(text, 'Severity')), 'Raised to Medium 2026-09-12')
  assert.equal(leading(statusLine(text, 'Origin')), 'self-found after all')
})

test('a value that is only struck text has no value', () => {
  assert.equal(leading(statusLine(record('- **Severity:** ~~Low~~'), 'Severity')), '—')
  assert.equal(leading(undefined), '—')
})

test('a line that goes on is read whole, and one whose value starts on the next line is not missing', () => {
  const text = record(
    '- **State:** Draft',
    '- **Severity:**',
    '  High — a false green',
    '- **Origin:** found by the enforcement review of',
    "  [plan 0001](../plans/0001-a.md)'s task 7 — on the second pass",
    '- **Reported:** 2026-01-01',
  )
  assert.equal(leading(statusLine(text, 'Severity')), 'High')
  assert.equal(
    leading(statusLine(text, 'Origin')),
    "found by the enforcement review of [plan 0001](../plans/0001-a.md)'s task 7",
  )
  assert.deepEqual(lacking(text), [])
})

test('a link is kept whole where the cut would fall inside it', () => {
  assert.equal(leading('review of [a. b (c)](./x.md) — later'), 'review of [a. b (c)](./x.md)')
})

test('CRLF line ends read as LF ones', () => {
  const text = record(
    '- **State:** Draft',
    '- **Severity:** Low — x',
    '- **Origin:** inbound · y',
  ).replace(/\n/g, '\r\n')
  assert.equal(leading(statusLine(text, 'Severity')), 'Low')
  assert.equal(leading(statusLine(text, 'Origin')), 'inbound')
})

test('a missing line is named, and a line outside ## Status is not read', () => {
  assert.deepEqual(lacking(record('- **State:** Draft', '- **Origin:** self-found')), ['Severity'])
  assert.equal(statusLine('# Bug 9002: no status\n\n- **Severity:** Low\n', 'Severity'), undefined)
})
