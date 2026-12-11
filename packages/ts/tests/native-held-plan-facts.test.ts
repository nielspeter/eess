// The facts eess-ts reads off a builder alone (`describeRule()`, `globs()`, `assertsCardinality()`,
// `declaresEmpty()`) over a project the caller built by hand are asked of the project as it is now,
// freezing none of its populations (finding 6039), and the engine answers them off the plan. The
// native host reads that project once for them, not again for each: an explain run asking a hundred
// of them grew by a copy of the project's file list each time (finding 6065).
import { describe, it, expect, afterEach } from 'vitest'
import { Project } from 'ts-morph'
import { classes, functions, modules } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'
import type { ArchProject } from '../src/core/project.js'

afterEach(() => {
  resetProjectCache()
})

/** A project built by hand over `files`, counting each read of its `getSourceFiles()`. */
function held(files: Record<string, string>): {
  tsm: Project
  p: ArchProject
  reads: { count: number }
} {
  const tsm = new Project({ useInMemoryFileSystem: true })
  for (const [path, text] of Object.entries(files)) tsm.createSourceFile(path, text)
  const reads = { count: 0 }
  return {
    tsm,
    reads,
    p: {
      tsConfigPath: '/tsconfig.json',
      _project: tsm,
      getSourceFiles: () => {
        reads.count += 1
        return tsm.getSourceFiles()
      },
    },
  }
}

describe('the facts read off the plan of a project built by hand', () => {
  it('read the project once, however many are asked, and freeze none of its populations', () => {
    const { tsm, p, reads } = held({
      '/src/a.ts': 'export class A {}\nexport function f(): void {}\n',
    })
    const rules = [
      classes(p)
        .should()
        .haveNameMatching(/^[A-Z]/)
        .rule({ id: 'facts/classes' }),
      functions(p)
        .should()
        .haveNameMatching(/^[a-z]/)
        .rule({ id: 'facts/functions' }),
      modules(p).should().notImportFrom('**/db/**').rule({ id: 'facts/modules' }),
    ]
    const described = (): string[] => rules.map((r) => JSON.stringify(r.describeRule()))
    const first = described()
    for (const r of rules) {
      r.globs()
      r.assertsCardinality()
      r.declaresEmpty()
    }
    const again = described()
    // Not vacuous: each rule is described, the same each time.
    expect(first.every((d) => d.includes('facts/'))).toBe(true)
    expect(again).toEqual(first)
    expect(reads.count).toBe(1)
    // An edit after them is read by the next rule that collects the project.
    tsm.createSourceFile('/src/z.ts', 'export class Zed {}\n')
    expect(
      classes(p)
        .subjects()
        .map((s) => s.getName()),
    ).toEqual(['A', 'Zed'])
  })
})
