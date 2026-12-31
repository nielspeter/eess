/**
 * docs/modules.md, "What a Module Loads": the files its comments write are written, and its two rules are run over
 * them. The first passes over the way through the other file, and the second finds the import there.
 */
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { modules, project } from '../../src/index.js'
import type { ArchProject } from '../../src/index.js'
import { repoRoot } from '../roots.js'

const page = readFileSync(join(repoRoot, 'docs/modules.md'), 'utf8')
const section = page.split('### What a Module Loads\n')[1]?.split('\n### ')[0] ?? ''
/** Each file the example's comments write, `// src/cli.ts: import …`. */
const files = [...section.matchAll(/^\/\/ (src\/\S+\.ts): +(import .*)$/gm)]

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-page-'))
  mkdirSync(join(dir, 'src'))
  const compilerOptions = { module: 'nodenext', target: 'es2022', types: [] }
  writeFileSync(join(dir, 'package.json'), '{ "type": "module" }')
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions, include: ['src'] }))
  for (const [, file = '', text = ''] of files) writeFileSync(join(dir, file), `${text}\n`)
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const found = (rule: { violations(): { file: string }[] }): string[] =>
  rule.violations().map((v) => basename(v.file))

describe('docs/modules.md: what a module loads', () => {
  it('writes the two files and the two rules that are run here', () => {
    expect(files.map(([, file]) => file)).toEqual(['src/cli.ts', 'src/totals.ts'])
    const rules = [...section.matchAll(/^modules\(p\)\S*$/gm)].map(([rule]) => rule)
    expect(rules).toEqual([
      "modules(p).that().resideInFile('src/cli.ts').should().notImportFrom('node:sqlite').check()",
      "modules(p).that().resideInFolder('src/**').should().notImportFrom('node:sqlite').check()",
    ])
  })

  it('passes over the way through another file where the rule selects one', () => {
    const rule = modules(p).that().resideInFile('src/cli.ts').should().notImportFrom('node:sqlite')
    expect(found(rule)).toEqual([])
  })

  it('finds the import where the rule selects every file', () => {
    const rule = modules(p).that().resideInFolder('src/**').should().notImportFrom('node:sqlite')
    expect(found(rule)).toEqual(['totals.ts'])
  })
})
