import { expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * A monorepo whose root and packages install different real ts-morphs (bug 0736): the fixture of
 * `tests/cli/ts-morph-numberings.test.ts` and `tests/cli/ts-morph-loaded.test.ts`. The ts-morphs are
 * devDependencies under an alias: 24 (TypeScript 5.6), 27 (5.9) and 28 (6.0).
 */

export const PKG = path.resolve(import.meta.dirname, '../..')
export const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const require = createRequire(path.join(PKG, 'package.json'))

/** The folder of a real ts-morph: the one pinned of a major version, or the one this package installs (in CI also the newest 28). */
export const tsMorph = (which: 24 | 27 | 28 | 'installed'): string =>
  path.dirname(
    require.resolve(`ts-morph${which === 'installed' ? '' : `-${String(which)}`}/package.json`),
  )

const tmpDirs: string[] = []
afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

const SOURCE = `export class A {
  u: string | number = 1
  s = ''
  any: any
}
// a comment
export const o = { k: String(1) }
export const text = String(1)
export function f(a = text) {
  return a
}
`

interface Layout {
  /** The ts-morph installed at the root, the working directory. */
  readonly root?: 24 | 27 | 28
  /** The ts-morph installed in `packages/x`. */
  readonly pkg?: 24 | 27 | 28
  /** Files to write, by their path under the root. */
  readonly files: Record<string, string>
  /** Ts-morphs installed in other folders, by the folder. */
  readonly others?: Readonly<Record<string, 24 | 27 | 28>>
  readonly compilerOptions?: Record<string, unknown>
}

/** A monorepo laid out as `l` says, its eess-ts this package's build. */
export function monorepo(l: Layout): string {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-numberings-')))
  tmpDirs.push(dir)
  const write = (file: string, text: string): void => {
    fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true })
    fs.writeFileSync(path.join(dir, file), text)
  }
  const link = (target: string, at: string): void => {
    fs.mkdirSync(path.dirname(path.join(dir, at)), { recursive: true })
    fs.symlinkSync(target, path.join(dir, at))
  }
  write('package.json', JSON.stringify({ name: 'demo', type: 'module' }))
  write('packages/x/package.json', JSON.stringify({ name: 'demo-x', type: 'module' }))
  write(
    'packages/x/tsconfig.json',
    JSON.stringify({
      compilerOptions: { module: 'nodenext', strict: true, target: 'es2022', ...l.compilerOptions },
      include: ['src'],
    }),
  )
  write('packages/x/src/a.ts', SOURCE)
  link(PKG, 'node_modules/@nielspeter/eess-ts')
  if (l.root !== undefined) link(tsMorph(l.root), 'node_modules/ts-morph')
  if (l.pkg !== undefined) link(tsMorph(l.pkg), 'packages/x/node_modules/ts-morph')
  for (const [at, major] of Object.entries(l.others ?? {}))
    link(tsMorph(major), path.join(at, 'node_modules/ts-morph'))
  for (const [file, text] of Object.entries(l.files)) write(file, text)
  return dir
}

/** Another install of the ts-morph `which` in `folder`: its own copy, so its classes are others. */
export function secondInstall(which: 27 | 28 | 'installed', folder: string): void {
  const modules = path.join(folder, 'node_modules')
  // Its dependencies are linked below, from where they resolve their own.
  const own = path.join(tsMorph(which), 'node_modules')
  fs.cpSync(tsMorph(which), path.join(modules, 'ts-morph'), {
    recursive: true,
    filter: (from) => !from.startsWith(own),
  })
  const from = createRequire(path.join(tsMorph(which), 'package.json'))
  for (const [name, entry] of [
    ['@ts-morph/common', '@ts-morph/common/package.json'],
    ['code-block-writer', 'code-block-writer'],
  ] as const) {
    const real = from.resolve(entry)
    fs.mkdirSync(path.dirname(path.join(modules, name)), { recursive: true })
    fs.symlinkSync(real.slice(0, real.lastIndexOf(name) + name.length), path.join(modules, name))
  }
}

export interface Ran {
  readonly status: number | null
  readonly said: string
}
export function ran(
  dir: string,
  args: readonly string[],
  options: { cwd?: string; env?: Record<string, string> } = {},
): Ran {
  const r = spawnSync(process.execPath, args, {
    cwd: path.join(dir, options.cwd ?? ''),
    encoding: 'utf8',
    // On GitHub the command line writes annotations, with no summary line: say the same everywhere.
    env: { ...process.env, GITHUB_ACTIONS: undefined, NO_COLOR: '1', ...options.env },
  })
  return { status: r.status, said: r.stdout + r.stderr }
}
/** `eess-ts check <rules>`, run at the root. */
export const checked = (dir: string, rules: string): Ran => ran(dir, [BIN, 'check', rules])
/** `node <script>`, run at the root: a programmatic `.check()`, whose rule file eess-ts cannot see. */
export const called = (dir: string, script: string): Ran => ran(dir, [script])

export const IMPORTS = `import * as eess from '@nielspeter/eess-ts'
import { SyntaxKind, SymbolFlags, TypeFlags, ScriptTarget, Project } from 'ts-morph'
import path from 'node:path'
const { project, classes, functions, modules, call, defineCondition, createViolation, isString, moduleNotContain } = eess
`
export const PROJECT = `const p = project('packages/x/tsconfig.json')\n`
/** A project built by hand, with the ts-morph the file imports. */
export const BY_HAND = `const tsConfigPath = path.resolve('packages/x/tsconfig.json')
const made = new Project({ tsConfigFilePath: tsConfigPath })
const p = { tsConfigPath, _project: made, getSourceFiles: () => made.getSourceFiles() }
`
/** A rule over the class `A` (`c`), which says what `read` gives. */
export const says = (read: string): string => `const rule = classes(p).should().satisfy(
  defineCondition('says', (cs, ctx) => cs.map((c) => createViolation(c, 'said ' + String(${read}), ctx))),
).rule({ id: 'demo/says' })
`
export const EXPORT = 'export default [rule]\n'
export const CHECK = 'rule.check()\n'

/** The type of a property of `A`. */
export const typeOf = (name: string): string =>
  `c.getProperties().find((x) => x.getName() === '${name}').getType()`
/** The flags of a property's type against the imported `TypeFlags`. */
export const flag = (name: string, type: string): string =>
  `(${typeOf(name)}.getFlags() & TypeFlags.${type}) !== 0`

/** What a refusal says: the value by name, both ts-morphs by version and folder, and the remedy. */
export function expectRefused(r: Ran, value: string, majors: readonly (24 | 27 | 28)[]): void {
  expect(r.status).not.toBe(0)
  expect(r.said).not.toMatch(/said (true|false)/)
  expect(r.said).toContain(value)
  for (const major of majors) {
    expect(r.said).toContain(`ts-morph ${String(major)}.`)
    expect(r.said).toContain(tsMorph(major))
  }
  expect(r.said).toMatch(/Fix: install one ts-morph version for both, or compare by name/)
}

/** A matcher the adopter wrote, by the kind of a property assignment as its ts-morph numbers it. */
export const MATCHER = `const matcher = {
  description: 'a property assignment',
  syntaxKinds: [SyntaxKind.PropertyAssignment],
  matches: (n) => n.getKind() === SyntaxKind.PropertyAssignment,
}
const rule = modules(p).should().satisfy(moduleNotContain(matcher)).rule({ id: 'demo/matcher' })
`
/** How many nodes of the file have a kind eess-ts's own matcher names. */
export const CALLS = `c.getSourceFile().getDescendants().filter((n) => call('x').syntaxKinds.includes(n.getKind())).length`

/** `f`'s parameter is a `string` only TypeScript's checker can say: its default is another constant's type. */
export const TYPE = `const rule = functions(p).should().notAcceptParameterOfType(isString()).rule({ id: 'demo/type' })\n`
export const FOUND = /f parameter "a" has type "string"/
