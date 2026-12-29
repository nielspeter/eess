import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type SourceFile } from 'ts-morph'
import { definePredicate, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1150: the doc comment of a directive (`"use strict"`, `"use client"`) stood beside its statement
 * and before it, where TypeScript has it in the statement. Every accessor of the same nodes is
 * `native/conformance/cases/ts-view/directive-comments.json`.
 */
const FILES: Record<string, string> = {
  'client.ts': '/** A form. */\n"use client"\nexport const form = 1\n',
  'body.ts': 'export function f(): void {\n  /** Strict. */\n  "use strict"\n}\n',
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1150-'))
  mkdirSync(join(dir, 'src'))
  for (const [name, text] of Object.entries(FILES)) writeFileSync(join(dir, 'src', name), text)
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** Each node a function finds, in the order it finds them, and what holds it. */
const nodesOf = (f: SourceFile): string[] =>
  f
    .getDescendants()
    .map((n) => `${n.getKindName()} in ${String(n.getParent()?.getKindName())}: ${n.getText()}`)

it.each(Object.keys(FILES))('the doc comment of a directive is in its statement (%s)', (name) => {
  let seen: string[] = []
  const look = definePredicate<SourceFile>('be looked at', (f) => {
    seen = nodesOf(f)
    return true
  })
  const one = modules(project(join(dir, 'tsconfig.json')))
    .that()
    .resideInFile(`**/${name}`)
  one.and().satisfy(look).should().notImportFrom('**/nowhere/**').violations()
  const tsm = new Project({ useInMemoryFileSystem: true })
  expect(seen).toEqual(nodesOf(tsm.createSourceFile('/f.ts', FILES[name] ?? '')))
  expect(seen.filter((n) => n.startsWith('JSDoc '))).toEqual([
    expect.stringContaining('in ExpressionStatement'),
  ])
})
