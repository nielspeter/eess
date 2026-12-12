/**
 * Glob diagnosis (plan 0069 R2a).
 *
 * The rule these tests exist to hold: a fault names a cause ONLY when the fix
 * is a transformation that can be verified. Earlier revisions of this message
 * asserted "the directory does not exist" and "append `/**`", and each was
 * false on a reachable input. Under ADR-008 a confidently wrong cause is worse
 * than an honest list, because the agent acts on it.
 */
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { describe, it, expect, onTestFinished } from 'vitest'
import { Project } from 'ts-morph'
import { syntacticFault } from '../../src/core/glob-diagnosis.js'
import { diskSet } from '../../src/core/disk-set.js'
import type { ArchProject } from '../../src/core/project.js'

/** A project with no files, for exercising the disk-set guards. */
function emptyProject(tsConfigPath: string): ArchProject {
  return {
    tsConfigPath,
    _project: new Project({ useInMemoryFileSystem: true }),
    getSourceFiles: () => [],
  }
}

/**
 * A throwaway directory that is cleaned up even when an assertion fails, and
 * whose `.git` marker pins `discoverIdentityRoot` to it.
 *
 * Both matter. `fs.rmSync` as the last statement of a test leaks the tree on
 * the failure path — which is the path these tests exist to take. And without
 * the marker the root discovery walks ancestors looking for `.git`, a
 * workspace marker or any `package.json`, so what gets walked depends on
 * where the OS put the temp directory.
 */
function tempRoot(prefix: string): string {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), prefix))
  onTestFinished(() => {
    fs.rmSync(root, { recursive: true, force: true })
  })
  fs.writeFileSync(path.join(root, '.git'), '')
  return root
}

describe('syntactic faults', () => {
  it('a "./" segment anywhere, not just leading', () => {
    expect(syntacticFault('./src/**', 'file-path')).toBe('dot-segment')
    expect(syntacticFault('**/./src/**', 'file-path')).toBe('dot-segment')
  })

  it('an already-anchored glob is not reported unanchored', () => {
    expect(syntacticFault('**/src/**', 'file-path')).toBeUndefined()
    expect(syntacticFault('/abs/src/**', 'file-path')).toBeUndefined()
    expect(syntacticFault('C:/abs/src/**', 'file-path')).toBeUndefined()
  })

  it('a bare package specifier is exempt — it is a working rule, not an unanchored glob', () => {
    // After the bug 0014 fix `notImportFrom('fastify')` works. Reporting it as
    // unanchored would tell the user to break a rule that is correct.
    expect(syntacticFault('fastify', 'import-target')).toBeUndefined()
    expect(syntacticFault('@scope/pkg', 'specifier')).toBeUndefined()
    expect(syntacticFault('handleRequest', 'literal')).toBeUndefined()
  })
})

describe('the disk set', () => {
  it('is not consulted on a project whose tsconfig path is not absolute', () => {
    // `path.dirname('in-memory')` is '.', which would walk the real CWD and
    // make the fault depend on where the suite was run. Two doubles in this
    // repo's own suite use exactly that value.
    expect(diskSet(emptyProject('in-memory')).classify('**/anything/**')).toBe('not-determined')
  })

  it('is not consulted on an absolute path that does not exist', () => {
    // Six of the eight synthetic doubles are this shape — /repo, /virtual,
    // /mem. `isAbsolute` waves all six through, so the existence check is the
    // half that actually stops `readdirSync` throwing from inside a guard.
    expect(diskSet(emptyProject('/repo/tsconfig.json')).classify('**/anything/**')).toBe(
      'not-determined',
    )
  })

  it('classifies containment TRANSITIVELY, not by immediate parent', () => {
    // The `docs/` case. A directory whose only TypeScript lives one level down
    // must not be reported as containing none — that is a false statement in
    // the one message whose entire defence is that it states only facts.
    const root = tempRoot('archunit-disk-')
    fs.mkdirSync(path.join(root, 'docs', 'nested'), { recursive: true })
    fs.writeFileSync(path.join(root, 'docs', 'nested', 'config.ts'), 'export const x = 1\n')
    fs.mkdirSync(path.join(root, 'assets'), { recursive: true })
    fs.writeFileSync(path.join(root, 'assets', 'logo.svg'), '<svg/>')
    fs.writeFileSync(path.join(root, 'tsconfig.json'), '{}')

    const disk = diskSet(emptyProject(path.join(root, 'tsconfig.json')))
    expect(disk.classify('**/docs')).toBe('holds-typescript')
    expect(disk.classify('**/assets')).toBe('no-typescript')
    expect(disk.classify('**/not-a-real-directory')).toBe('absent')
  })

  it('counts .d.ts as TypeScript', () => {
    // A `types/` directory of pure declarations reported "this path exists but
    // contains no TypeScript", which is false. They ARE TypeScript for the
    // question this set answers.
    const root = tempRoot('archunit-dts-')
    fs.mkdirSync(path.join(root, 'types'), { recursive: true })
    fs.writeFileSync(path.join(root, 'types', 'global.d.ts'), 'declare const x: number\n')
    fs.writeFileSync(path.join(root, 'tsconfig.json'), '{}')
    expect(diskSet(emptyProject(path.join(root, 'tsconfig.json'))).classify('**/types')).toBe(
      'holds-typescript',
    )
  })

  it('does not call an existing non-TypeScript file absent', () => {
    // `absent` was derived from the TypeScript-only set, so any path holding a
    // .md or .json was reported as not existing — and `absent` carries no
    // advice, so the caller fell back to a cause list beginning "a path
    // segment is misspelled".
    const root = tempRoot('archunit-nonts-')
    fs.mkdirSync(path.join(root, 'notes'), { recursive: true })
    fs.writeFileSync(path.join(root, 'notes', 'readme.md'), '# hi')
    fs.writeFileSync(path.join(root, 'tsconfig.json'), '{}')
    const disk = diskSet(emptyProject(path.join(root, 'tsconfig.json')))
    expect(disk.classify('**/notes/readme.md')).toBe('no-typescript')
    expect(disk.classify('**/notes/nothing-here.md')).toBe('absent')
  })

  it('classifies per GLOB, so a glob straddling both categories reports the tsconfig cause', () => {
    // One glob routinely matches paths of both kinds — `**/tests/**` matched
    // 44 directories of mixed kind on the monorepo this was gated against.
    const root = tempRoot('archunit-straddle-')
    fs.mkdirSync(path.join(root, 'pkg', 'a'), { recursive: true })
    fs.mkdirSync(path.join(root, 'pkg', 'b'), { recursive: true })
    fs.writeFileSync(path.join(root, 'pkg', 'a', 'index.ts'), 'export const x = 1\n')
    fs.writeFileSync(path.join(root, 'pkg', 'b', 'notes.md'), '# notes')
    fs.writeFileSync(path.join(root, 'tsconfig.json'), '{}')

    expect(diskSet(emptyProject(path.join(root, 'tsconfig.json'))).classify('**/pkg/*')).toBe(
      'holds-typescript',
    )
  })
})
