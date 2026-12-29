import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { comment, functions, noStubComments, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1154: a function's own comment that follows another one on the same line, before the function or
 * after it, is the function's, as it is to TypeScript, and `functions()` passed over it. What 0.16.0
 * finds is `FOUND`.
 */
const FILES: Record<string, string> = {
  'method.ts': 'export class K {\n  /** its doc */ // TODO one\n  m() { return 1 }\n}\n',
  'method-block.ts': 'export class K {\n  /* why */ /* TODO two */\n  m() { return 1 }\n}\n',
  'function.ts':
    'export const a = 1\n/** its doc */ // TODO three\nexport function f() { return 1 }\n',
  'first.ts': '/** its doc */ // TODO four\nexport function f() { return 1 }\n',
  'after.ts': 'export function f() { return 1 } /* why */ // TODO five\n',
  'arrow.ts': 'export const a = 1\n/** its doc */ // TODO six\nexport const f = () => 1\n',
}
const FOUND = [
  'after.ts: f contains comment matching /TODO/ at line 1',
  'arrow.ts: f contains comment matching /TODO/ at line 2',
  'first.ts: f contains comment matching /TODO/ at line 1',
  'function.ts: f contains comment matching /TODO/ at line 2',
  'method-block.ts: K.m contains comment matching /TODO/ at line 2',
  'method.ts: K.m contains comment matching /TODO/ at line 2',
]

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1154-'))
  mkdirSync(join(dir, 'src'))
  for (const [name, text] of Object.entries(FILES)) writeFileSync(join(dir, 'src', name), text)
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

it('functions() finds a comment that follows another one on its line', () => {
  const p = project(join(dir, 'tsconfig.json'))
  const found = functions(p).should().notContain(comment(/TODO/)).violations()
  expect(found.map((v) => `${basename(v.file)}: ${v.message}`).sort()).toEqual(FOUND)
  const stubs = functions(p).should().satisfy(noStubComments()).violations()
  expect(stubs.map((v) => basename(v.file)).sort()).toEqual(Object.keys(FILES).sort())
})
