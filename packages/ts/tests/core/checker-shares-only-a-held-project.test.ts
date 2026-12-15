import { describe, it, expect, afterEach } from 'vitest'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { project, resetProjectCache, tsMorphProjectOf } from '../../src/core/project.js'

/**
 * Bug 0725's review: a type read is answered by the project's own TypeScript and lib files, and a
 * ts-morph project eess-ts makes itself (for an element of a file the engine builds no view of,
 * finding 4923: `tsMorphProjectOf`) carries ts-morph's TypeScript and its copies of the lib files.
 * The checker shares a ts-morph project's program only once the caller holds it (`_project`), so
 * the same read answers the same before and after eess-ts made one.
 */

const tmpDirs: string[] = []

function fixture(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-held-program-'))
  tmpDirs.push(dir)
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(path.join(dir, 'src', 'a.ts'), 'export class A {\n  e: Error = new Error()\n}\n')
  return path.join(dir, 'tsconfig.json')
}

/** Where `Error` is declared, as a caller's function reads it from `project()`'s files. */
function errorDeclaredIn(tsconfig: string): string {
  const [file] = project(tsconfig).getSourceFiles()
  const declaration = file
    ?.getClasses()[0]
    ?.getProperties()[0]
    ?.getType()
    .getSymbol()
    ?.getDeclarations()[0]
  return declaration?.getSourceFile().getFilePath() ?? '(none)'
}

afterEach(() => {
  resetProjectCache()
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe('the checker shares only a ts-morph project the caller holds (bug 0725)', () => {
  it("a type read is the project TypeScript's after eess-ts made a ts-morph project of its own", () => {
    const tsconfig = fixture()
    expect(tsMorphProjectOf(tsconfig)).toBeUndefined()
    project(tsconfig)
    expect(tsMorphProjectOf(tsconfig)).toBeDefined()
    const read = errorDeclaredIn(tsconfig)
    expect(read).toMatch(/\/typescript\/lib\/lib\.es5\.d\.ts$/)
    expect(read).not.toBe('/node_modules/typescript/lib/lib.es5.d.ts')
  })

  it("a caller who holds the ts-morph project reads ts-morph's world", () => {
    const tsconfig = fixture()
    const held: unknown = project(tsconfig)._project
    expect(held).toBeDefined()
    expect(errorDeclaredIn(tsconfig)).toBe('/node_modules/typescript/lib/lib.es5.d.ts')
  })
})
