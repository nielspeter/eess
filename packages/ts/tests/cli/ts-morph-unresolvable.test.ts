import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0725: eess-ts runs with no ts-morph at all (ADR-025 clause 10: ts-morph never judges, and the
 * checker is TypeScript's own). These drive the BUILT package, as an adopter's process loads it, under
 * a preload that makes `ts-morph` and `@ts-morph/*` unresolvable to every `import` and `require`
 * in the process (`module.registerHooks`), and records any module of theirs that loads anyway.
 */

const PKG = path.resolve(import.meta.dirname, '../..')
const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const tmpDirs: string[] = []

/** The preload: ts-morph's packages do not resolve, and a module of theirs that loads is written down. */
const BLOCK = `import { registerHooks } from 'node:module'
import { writeFileSync } from 'node:fs'
const blocked = (s) => s === 'ts-morph' || s.startsWith('ts-morph/') || s.startsWith('@ts-morph/')
const loaded = []
registerHooks({
  resolve(specifier, context, next) {
    if (blocked(specifier)) {
      const error = new Error("Cannot find module '" + specifier + "' (blocked by the test)")
      error.code = context.conditions?.includes('require') ? 'MODULE_NOT_FOUND' : 'ERR_MODULE_NOT_FOUND'
      throw error
    }
    return next(specifier, context)
  },
  load(url, context, next) {
    if (/\\/(ts-morph|@ts-morph)\\//.test(url)) loaded.push(url)
    return next(url, context)
  },
})
process.on('exit', () => writeFileSync(process.env.BLOCK_OUT, JSON.stringify(loaded)))
`

function project(files: Record<string, string>): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-unresolvable-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  for (const [name, text] of Object.entries(files)) fs.writeFileSync(path.join(dir, name), text)
  fs.writeFileSync(path.join(dir, 'block.mjs'), BLOCK)
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(PKG, path.join(scope, 'eess-ts'))
  return dir
}

/** The test's environment, without the log of the checkers the run builds, which names its paths. */
function environment(): NodeJS.ProcessEnv {
  const env = { ...process.env }
  delete env['EESS_VIEW_CHECKER_LOG']
  return env
}

/** `node --import block.mjs …args` in `dir`: its exit, its output, and the ts-morph modules that loaded. */
function run(
  dir: string,
  args: string[],
): { status: number | null; stdout: string; stderr: string; loaded: string[] } {
  const out = path.join(dir, 'loaded.json')
  const r = spawnSync(process.execPath, ['--import', path.join(dir, 'block.mjs'), ...args], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...environment(), BLOCK_OUT: out, NO_COLOR: '1' },
  })
  const loaded: unknown = JSON.parse(fs.readFileSync(out, 'utf8'))
  return {
    status: r.status,
    stdout: r.stdout,
    stderr: r.stderr,
    loaded: Array.isArray(loaded) ? loaded.map(String) : ['(unreadable)'],
  }
}

/** Every `exports` entry of eess-ts's manifest but `./cli`, which runs the command line when imported. */
function entries(): string[] {
  const manifest: unknown = JSON.parse(fs.readFileSync(path.join(PKG, 'package.json'), 'utf8'))
  const exportsField =
    typeof manifest === 'object' && manifest !== null && 'exports' in manifest
      ? manifest.exports
      : undefined
  const keys =
    typeof exportsField === 'object' && exportsField !== null ? Object.keys(exportsField) : []
  return keys
    .filter((k) => k !== './cli')
    .map((k) => (k === '.' ? '@nielspeter/eess-ts' : `@nielspeter/eess-ts${k.slice(1)}`))
}

const SOURCE =
  'export class A {\n  x = 1\n  y: string = ""\n}\n\nexport function f(): string {\n  return ""\n}\n'

const RULES = `import { project, classes, functions, defineCondition, createViolation } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

const typed = defineCondition('reads its nodes and their types', (cs, ctx) =>
  cs.map((c) =>
    createViolation(
      c,
      c.getKindName() + ' ' + c.getName() + ' ' + c.getProperties().map((x) => x.getName() + ':' + x.getType().getText()).join(','),
      ctx,
    ),
  ),
)

export default [
  classes(p).should().satisfy(typed).rule({ id: 'demo/typed' }),
  functions(p).that().haveReturnType('string').should().notExist().rule({ id: 'demo/returns' }),
]
`

afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe('eess-ts runs with ts-morph unresolvable (bug 0725)', () => {
  it('the eess-ts manifest declares ts-morph as a peer and no dependency', () => {
    // Bug 0732: ts-morph's types are part of eess-ts's public API (the nodes an adopter's own
    // predicates and conditions receive), so it is a peer the adopter shares, installed by default
    // (npm 7+), not an optional one; its range admits 28 since the view writes every enum in the
    // numbering of the adopter's ts-morph (bug 0734); and its tests pin 27 as a devDependency, CI
    // running them on 28 too.
    const manifest: unknown = JSON.parse(fs.readFileSync(path.join(PKG, 'package.json'), 'utf8'))
    const field = (name: string): unknown =>
      typeof manifest === 'object' && manifest !== null && name in manifest
        ? Reflect.get(manifest, name)
        : undefined
    expect(field('dependencies')).not.toHaveProperty('ts-morph')
    expect(field('peerDependencies')).toHaveProperty('ts-morph', '^27.0.2 || ^28.0.0')
    expect(field('peerDependenciesMeta')).not.toHaveProperty('ts-morph')
    expect(field('devDependencies')).toHaveProperty('ts-morph', '^27.0.2')
  })

  it('the preload leaves ts-morph unresolvable to import and require', () => {
    const dir = project({
      'probe.mjs':
        "import { createRequire } from 'node:module'\n" +
        "let imported = 'resolved'\ntry { await import('ts-morph') } catch (e) { imported = e.code }\n" +
        "let required = 'resolved'\ntry { createRequire(import.meta.url)('@ts-morph/common') } catch (e) { required = e.code }\n" +
        'console.log(imported + " " + required)\n',
    })
    const r = run(dir, ['probe.mjs'])
    expect(r.stdout.trim()).toBe('ERR_MODULE_NOT_FOUND MODULE_NOT_FOUND')
    expect(r.loaded).toEqual([])
  })

  it('every exports entry of eess-ts loads with ts-morph unresolvable', () => {
    const names = entries()
    expect(names.length).toBeGreaterThan(10)
    const dir = project({
      'load.mjs':
        `for (const name of ${JSON.stringify(names)}) {\n` +
        '  const m = await import(name)\n' +
        "  if (Object.keys(m).length === 0) throw new Error(name + ' exports nothing')\n" +
        '}\n' +
        "console.log('loaded ' + " +
        String(names.length) +
        ')\n',
    })
    const r = run(dir, ['load.mjs'])
    expect(r.stderr).toBe('')
    expect(r.stdout.trim()).toBe(`loaded ${String(names.length)}`)
    expect(r.loaded).toEqual([])
  })

  it('the command line judges a rule that reads nodes and types with ts-morph unresolvable', () => {
    const dir = project({ 'arch.rules.ts': RULES })
    fs.writeFileSync(path.join(dir, 'src', 'a.ts'), SOURCE)
    const r = run(dir, [BIN, 'check', 'arch.rules.ts', '--format', 'json'])
    const report: unknown = JSON.parse(r.stdout)
    const violations =
      typeof report === 'object' &&
      report !== null &&
      'violations' in report &&
      Array.isArray(report.violations)
        ? report.violations
        : []
    const messages = violations.map((v: unknown) =>
      typeof v === 'object' && v !== null && 'message' in v ? String(v.message) : '',
    )
    expect(r.stderr).not.toMatch(/ts-morph|Cannot find module/)
    expect(messages).toContain('ClassDeclaration A x:number,y:string')
    expect(messages.some((m) => m.includes('f'))).toBe(true)
    expect(r.status).toBe(1)
    expect(r.loaded).toEqual([])
  })

  it("project()'s ts-morph project is refused by name where ts-morph does not resolve", () => {
    const dir = project({
      'held.mjs':
        "import { project } from '@nielspeter/eess-ts'\n" +
        "try { project('tsconfig.json')._project; console.log('handed') } catch (e) { console.log(e.message) }\n",
    })
    const r = run(dir, ['held.mjs'])
    expect(r.stdout).toMatch(/ts-morph/)
    expect(r.stdout).toMatch(/add `ts-morph` to your project's devDependencies/)
    expect(r.loaded).toEqual([])
  })
})
