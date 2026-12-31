// eess-ts bug 0720: a handle keeps the TypeScript projects its bindings read between requests, and
// hands one to a later request only while every path its read touched is as it was. A class added
// after a binding ran is seen by the next, on the same handle, as a fresh process sees it.
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { project } from '@nielspeter/eess-ts'
import { diagram } from '@nielspeter/eess-mermaid'
import { diagramMatchesCode } from '../src/mermaid-ts.js'

// A read of a path changed two seconds before it began, or earlier, is kept by its stamps alone.
const GRAIN = 2100
const wait = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms))

let dir = ''
beforeAll(async () => {
  dir = mkdtempSync(join(tmpdir(), 'eess-crossval-follows-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  writeFileSync(join(dir, 'src/a.ts'), 'export class A {}\n')
  await wait(GRAIN)
}, 15_000)
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const findings = (): string[] =>
  diagramMatchesCode(diagram('classDiagram\n  class A\n'), project(join(dir, 'tsconfig.json')), {
    report: 'return',
  }).map((v) => v.message)

describe('a binding on a reused handle reads the project again once it changed (eess-ts bug 0720)', () => {
  it('a class added after a binding ran is a finding of the next', () => {
    expect(findings()).toEqual([])
    writeFileSync(join(dir, 'src/b.ts'), 'export class B {}\n')
    expect(findings()).toEqual([
      expect.stringMatching(/TS class "B" has no matching diagram class/),
    ])
  })
})
