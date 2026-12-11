import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { findFinishedNotClosed } from './finished-not-closed.mjs'

// Bug 0670: a record in its lane's done folder is closed by placement and skipped. The lanes write
// the folder slash-wrapped (`'/completed/'`, as `scripts/lib/ledger-lanes.mjs` does); the skip once
// wrapped it again, searched `//completed//` and never fired.
const RECORD =
  '# Plan 0001: x\n\n**State:** Draft\n\n## Verification\n\n- [x] built\n- [x] tested\n'

function lane(cwd) {
  return {
    roots: ['work/plans/**'],
    cwd,
    doneFolders: ['/completed/'],
    states: ['Draft', 'Done'],
    terminalStates: ['Done'],
  }
}

function at(relPath) {
  const cwd = mkdtempSync(join(tmpdir(), 'finished-not-closed-'))
  try {
    mkdirSync(join(cwd, relPath, '..'), { recursive: true })
    writeFileSync(join(cwd, relPath), RECORD)
    const { violations, examined } = findFinishedNotClosed([lane(cwd)])
    return { rules: violations.map((v) => v.rule), examined }
  } finally {
    rmSync(cwd, { recursive: true, force: true })
  }
}

test('a Draft in its done folder with every box ticked is skipped, not reported', () => {
  const { rules, examined } = at('work/plans/completed/0001-x.md')
  assert.equal(examined, 0)
  assert.ok(!rules.includes('ledger/finished-not-closed'), rules.join(', '))
})

test('the same record in the live folder is reported finished-not-closed', () => {
  const { rules, examined } = at('work/plans/0001-x.md')
  assert.equal(examined, 1)
  assert.ok(rules.includes('ledger/finished-not-closed'), rules.join(', '))
})
