// eess-py's generated Python is what the emitter writes from its description (ADR-027 clause 2; plan
// 0686, task 81). CI runs it (`ci.yml`'s `py-tests`); task 76 makes it the `check:api` gate.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { emit, emitSteps, snake } from './emit-python.mjs'

const ROOT = join(import.meta.dirname, '..', '..')

test("eess-py's builder is what the emitter writes from its description", () => {
  const api = JSON.parse(readFileSync(join(ROOT, 'native/api/eess-py.json'), 'utf8'))
  const written = readFileSync(join(ROOT, 'packages/py/src/eess_py/_builder.py'), 'utf8')
  assert.equal(
    emit(api, 'native/api/eess-py.json'),
    written,
    'run node scripts/api/emit-python.mjs',
  )
  const steps = readFileSync(join(ROOT, 'packages/py/src/eess_py/_steps.py'), 'utf8')
  assert.equal(
    emitSteps(api, 'native/api/eess-py.json'),
    steps,
    'run node scripts/api/emit-python.mjs',
  )
})

test("a description's names in Python's spelling", () => {
  assert.equal(snake('doNotResideIn'), 'do_not_reside_in')
  assert.equal(snake('haveAReason'), 'have_a_reason')
  assert.equal(snake('exceptHandlers'), 'except_handlers')
  assert.equal(snake('and'), 'and_')
  assert.equal(snake('expectNonEmpty'), 'expect_non_empty')
})
