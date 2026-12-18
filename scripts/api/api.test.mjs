// The descriptions and the generated builders are what their tools write (ADR-027 clauses 2 and 3; plan
// 0686, tasks 75 and 81). Task 76 makes this the `check:api` gate in `validate` and CI.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { emit, snake } from './emit-python.mjs'

const ROOT = join(import.meta.dirname, '..', '..')

test("each dialect's description is what the extractor reads of its TypeScript builders", () => {
  const ran = spawnSync(process.execPath, [join(ROOT, 'scripts/api/extract.mjs'), '--check'], {
    encoding: 'utf8',
  })
  assert.equal(ran.status, 0, ran.stdout + ran.stderr)
  assert.match(ran.stdout, /extract: 38 classes, 341 methods, 27 entries, 129 recorded functions/)
})

test("eess-py's builder is what the emitter writes from its description", () => {
  const api = JSON.parse(readFileSync(join(ROOT, 'native/api/eess-py.json'), 'utf8'))
  const written = readFileSync(join(ROOT, 'packages/py/src/eess_py/_builder.py'), 'utf8')
  assert.equal(
    emit(api, 'native/api/eess-py.json'),
    written,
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
