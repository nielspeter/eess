import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import type { SourceFile } from 'ts-morph'
import type { ArchFunction, ArchProject } from '../src/index.js'
import {
  defineCondition,
  functions,
  matching,
  modules,
  pathUniverse,
  project,
  resetProjectCache,
  workspace,
} from '../src/index.js'
import { DiskRead } from '../src/native-disk-read.js'

/**
 * `resetProjectCache()` promises a project read anew. TypeScript's program was kept over it, by the
 * tsconfig's path, for as long as the garbage collector left it (bug 1172): a suite that writes its
 * files again at the same path, and `check --watch`, judged the types from before the edit.
 *
 * Two things keep these tests from passing by luck. `held` holds what a rule was handed, and by it
 * the program, so no collection ends it. And every file is two seconds old before it is first read:
 * one just written is never trusted to be unchanged, which would hide that an edit is not seen.
 */
const held: unknown[] = []
let root = ''
const compilerOptions = {
  module: 'esnext',
  moduleResolution: 'bundler',
  strict: true,
  types: [],
}

function write(name: string, files: Record<string, string>): void {
  for (const [file, text] of Object.entries(files)) {
    const full = path.join(root, name, file)
    fs.mkdirSync(path.dirname(full), { recursive: true })
    fs.writeFileSync(full, text)
  }
}
const at = (name: string, file = 'tsconfig.json'): string => path.join(root, name, file)

const tsconfig = JSON.stringify({ compilerOptions, include: ['src'] })
const returnsB = "import { b } from './b.js'\nexport function a() { return b }\n"

beforeAll(async () => {
  root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-reset-')))
  for (const name of ['written', 'same-length', 'followed', 'gone', 'held', 'workspace'])
    write(name, {
      'tsconfig.json': tsconfig,
      'src/a.ts': returnsB,
      'src/b.ts': 'export const b: number = 1\n',
    })
  write('added', { 'tsconfig.json': tsconfig, 'src/a.ts': returnsB })
  write('base', {
    'tsconfig.json': JSON.stringify({ extends: './base.json', include: ['src'] }),
    'base.json': JSON.stringify({ compilerOptions: { ...compilerOptions, strict: true } }),
    'src/a.ts': 'export function a(x?: string) { return x }\n',
  })
  write('disk', {
    'file.ts': 'a',
    'linked.ts': 'a',
    'other.ts': 'b',
    'folder/one.ts': '1',
    'kind/one.ts': '1',
  })
  fs.symlinkSync(at('disk', 'linked.ts'), at('disk', 'link.ts'))
  await new Promise((done) => setTimeout(done, 2100))
})

afterAll(() => {
  held.length = 0
  fs.rmSync(root, { recursive: true, force: true })
})

/** What `a()` returns, as a rule's own function reads it; the type itself is held. */
function returned(p: ArchProject): string {
  let text = ''
  const read = defineCondition<ArchFunction>('reads a type', (fns) => {
    for (const f of fns) {
      const type = f.getReturnType()
      held.push(type)
      text = type.getText()
    }
    return []
  })
  functions(p).that().haveNameMatching(/^a$/).should().satisfy(read).violations()
  return text
}

/** How many of the project's functions do not return `number`, by the rule eess-ts ships. */
const notNumbers = (p: ArchProject): number =>
  functions(p)
    .should()
    .haveReturnTypeMatching(matching(/^number$/))
    .violations().length

describe('resetProjectCache() and the types of a file written again at the same path (bug 1172)', () => {
  it('judges the type the file gives now', () => {
    expect([returned(project(at('written'))), notNumbers(project(at('written')))]).toEqual([
      'number',
      0,
    ])
    write('written', { 'src/b.ts': "export const b: string = 'two'\n" })
    resetProjectCache()
    expect([returned(project(at('written'))), notNumbers(project(at('written')))]).toEqual([
      'string',
      1,
    ])
  })

  it('judges it where the new text is as long as the old', () => {
    expect(returned(project(at('same-length')))).toBe('number')
    write('same-length', { 'src/b.ts': 'export const b: bigint = 1\n' })
    resetProjectCache()
    expect(returned(project(at('same-length')))).toBe('bigint')
  })

  it('hands a function that follows an import the file as it is, and does not refuse the rule', () => {
    const followed = (): string[] => {
      const texts: string[] = []
      const read = defineCondition<SourceFile>('follows', (files) => {
        for (const f of files) {
          for (const i of f.getImportDeclarations()) {
            const to = i.getModuleSpecifierSourceFile()
            held.push(to, i.getModuleSpecifier().getType())
            texts.push(to?.getFullText() ?? 'nothing')
          }
        }
        return []
      })
      modules(project(at('followed')))
        .should()
        .satisfy(read)
        .violations()
      return texts
    }
    expect(followed()).toEqual(['export const b: number = 1\n'])
    write('followed', { 'src/b.ts': 'export const b = 12\n' })
    resetProjectCache()
    expect(followed()).toEqual(['export const b = 12\n'])
  })

  it('reads a file that is there since, and not one that is gone', () => {
    expect([returned(project(at('added'))), returned(project(at('gone')))]).toEqual([
      'any',
      'number',
    ])
    write('added', { 'src/b.ts': 'export const b: number = 1\n' })
    fs.rmSync(at('gone', 'src/b.ts'))
    resetProjectCache()
    expect([returned(project(at('added'))), returned(project(at('gone')))]).toEqual([
      'number',
      'any',
    ])
  })

  it('reads the types of a workspace() so too', () => {
    const both = (): ArchProject => workspace([at('workspace')])
    expect(returned(both())).toBe('number')
    write('workspace', { 'src/b.ts': 'export const b: string = String(1)\n' })
    resetProjectCache()
    expect(returned(both())).toBe('string')
  })

  it('reads the options of a tsconfig whose base was written again', () => {
    const strict = (): unknown => project(at('base')).getCompilerOptions?.().strict
    expect([strict(), returned(project(at('base')))]).toEqual([true, 'string | undefined'])
    write('base', {
      'base.json': JSON.stringify({ compilerOptions: { ...compilerOptions, strict: false } }),
    })
    resetProjectCache()
    expect([strict(), returned(project(at('base')))]).toEqual([false, 'string'])
  })

  it('lists the files there are to a caller who holds the project over the reset', () => {
    const p = project(at('held'))
    const names = (paths: readonly string[]): string[] => paths.map((f) => path.basename(f))
    expect(names(pathUniverse(p).filePaths)).toEqual(['a.ts', 'b.ts'])
    write('held', { 'src/c.ts': 'export const c = 1\n' })
    resetProjectCache()
    expect(names(pathUniverse(p).filePaths)).toEqual(['a.ts', 'b.ts', 'c.ts'])
  })

  it('keeps the program where no file changed: a type is the object it was', () => {
    // Files of the repository, not of this test's making: read again, TypeScript would make another type.
    const poc = path.resolve(import.meta.dirname, 'fixtures/poc/tsconfig.json')
    const first = (): unknown => {
      let type: unknown
      const read = defineCondition<ArchFunction>('reads a type', (fns) => {
        type = fns[0]?.getReturnType()
        return []
      })
      functions(project(poc)).should().satisfy(read).violations()
      return type
    }
    const before = first()
    held.push(before)
    resetProjectCache()
    expect(before).toBeDefined()
    expect(first()).toBe(before)
  })
})

describe('what a program was read from (`DiskRead`)', () => {
  /** A read of `ask`, which holds while nothing changed, and whether it does after `change`. */
  function after(ask: (disk: DiskRead) => unknown, change: () => void): boolean {
    const disk = new DiskRead()
    ask(disk)
    expect(disk.holds()).toBe(true)
    change()
    return disk.holds()
  }

  it('no longer holds once a file it read is written, its time of modification put back', () => {
    const file = at('disk', 'file.ts')
    const { atime, mtime } = fs.statSync(file)
    const holds = after(
      (disk) => disk.textOf(file, 'utf-8'),
      () => {
        fs.writeFileSync(file, 'c')
        fs.utimesSync(file, atime, mtime)
      },
    )
    expect(holds).toBe(false)
  })

  it('no longer holds once a file it missed is there', () => {
    const file = at('disk', 'missing.ts')
    expect(
      after(
        (disk) => disk.isFile(file),
        () => fs.writeFileSync(file, ''),
      ),
    ).toBe(false)
  })

  it('no longer holds once a folder it listed has another entry', () => {
    const folder = at('disk', 'folder')
    expect(
      after(
        (disk) => disk.entriesOf(folder),
        () => fs.writeFileSync(path.join(folder, 'two.ts'), ''),
      ),
    ).toBe(false)
  })

  it('holds where a folder it only asked for has another entry', () => {
    const folder = at('disk', 'kind')
    expect(
      after(
        (disk) => disk.isFolder(folder),
        () => fs.writeFileSync(path.join(folder, 'two.ts'), ''),
      ),
    ).toBe(true)
  })

  it('no longer holds once a link names another file', () => {
    const link = at('disk', 'link.ts')
    expect(
      after(
        (disk) => disk.realOf(link),
        () => {
          fs.rmSync(link)
          fs.symlinkSync(at('disk', 'other.ts'), link)
        },
      ),
    ).toBe(false)
  })

  it('never holds a file written just before it was read, or a read it could not stamp', () => {
    const fresh = at('disk', 'fresh.ts')
    fs.writeFileSync(fresh, 'a')
    const disk = new DiskRead()
    disk.textOf(fresh, 'utf-8')
    const unstamped = new DiskRead()
    unstamped.isFile(at('disk', 'other.ts'))
    expect(unstamped.holds()).toBe(true)
    unstamped.unstamped()
    expect([disk.holds(), unstamped.holds()]).toEqual([false, false])
  })
})
