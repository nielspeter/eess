import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { createRequire } from 'node:module'
import { SyntaxKind } from 'ts-morph'

/**
 * Finding 6150: ts-morph, and the TypeScript it carries, take some 150 ms to load, and a run whose
 * rules the engine judges whole reads none of it, so eess-ts loaded it on its first use, not when
 * it is imported: a check over a project of no files was slower natively than stock's, which judges
 * nothing in TypeScript, though both loaded ts-morph. Since bug 0725 eess-ts loads no ts-morph at
 * all, and TypeScript, which the view and the checker read, on its first use. These drive the BUILT
 * command line with a preload that writes, as the process exits, which of the two were loaded (their
 * code: a manifest read to learn which TypeScript a ts-morph carries is not a load of it).
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const tmpDirs: string[] = []
/**
 * Whether the installed ts-morph carries a TypeScript of another minor than eess-ts's own (ts-morph
 * 28 carries 6.0): eess-ts then loads that TypeScript alone, `@ts-morph/common`'s `typescript.js`, to
 * number kinds as the adopter's ts-morph does (bug 0734), never ts-morph or `minimatch`.
 */
const CARRIES_ANOTHER_MINOR = ((): boolean => {
  const require = createRequire(import.meta.url)
  const common: unknown = createRequire(require.resolve('ts-morph'))(
    '@ts-morph/common/package.json',
  )
  const pinned = String(
    Reflect.get(Object(Reflect.get(Object(common), 'devDependencies')), 'typescript'),
  )
  const own: unknown = require('typescript/package.json')
  return (
    /^\D*(\d+\.\d+)\./.exec(pinned)?.[1] !==
    /^(\d+\.\d+)\./.exec(String(Reflect.get(Object(own), 'version')))?.[1]
  )
})()

const TS_MORPH = path.dirname(createRequire(import.meta.url).resolve('ts-morph/package.json'))

// ts-morph's own files, not those of a package npm nests under it (its `@ts-morph/common`, where two
// versions are installed: `carried` says that one).
const PRELOAD =
  "process.on('exit', () => { const ks = Object.keys(require.cache).filter((k) => !k.endsWith('/package.json')); require('node:fs').writeFileSync(process.env.LOADED_OUT, " +
  'JSON.stringify({ tsMorph: ks.some((k) => /\\/ts-morph\\/(?!node_modules\\/)|\\/@ts-morph\\/common\\/dist\\/ts-morph-common/.test(k)), ' +
  "carried: ks.some((k) => k.includes('/@ts-morph/common/dist/typescript.js')), " +
  "minimatch: ks.some((k) => k.includes('/node_modules/minimatch/')), " +
  "typescript: ks.some((k) => k.includes('/node_modules/typescript/')) })) })\n"

function project(rules: string, hoisted = false): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-unloaded-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(path.join(dir, 'src', 'a.ts'), 'export const a = 1\n')
  fs.writeFileSync(
    path.join(dir, 'arch.rules.ts'),
    "import { project, modules } from '@nielspeter/eess-ts'\n\nconst p = project('tsconfig.json')\n\n" +
      rules,
  )
  fs.writeFileSync(path.join(dir, 'preload.cjs'), PRELOAD)
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
  // npm's layout: eess-ts's ts-morph hoisted into the project, beside eess-ts (bug 0725's reviews).
  if (hoisted) fs.symlinkSync(TS_MORPH, path.join(dir, 'node_modules', 'ts-morph'))
  return dir
}

/** The check of the project's rule file: its exit, and whether ts-morph was loaded. */
function checked(dir: string): { status: number | null; loaded: unknown } {
  const out = path.join(dir, 'loaded.txt')
  const run = spawnSync(
    process.execPath,
    ['--require', path.join(dir, 'preload.cjs'), BIN, 'check', 'arch.rules.ts'],
    {
      cwd: dir,
      encoding: 'utf8',
      env: { ...process.env, LOADED_OUT: out },
    },
  )
  const loaded: unknown = JSON.parse(fs.readFileSync(out, 'utf8'))
  return { status: run.status, loaded }
}

afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe('ts-morph is never loaded, and TypeScript on its first use (finding 6150, bug 0725)', () => {
  it('a run the engine judges whole loads neither ts-morph nor TypeScript', () => {
    const dir = project(
      "export default [modules(p).that().resideInFolder('**/src/**').should().notImportFrom('**/nothing/**').rule({ id: 'demo/none' })]\n",
    )
    expect(checked(dir)).toEqual({
      status: 0,
      loaded: { tsMorph: false, carried: false, minimatch: false, typescript: false },
    })
  })

  it("a run that reads a file's nodes loads TypeScript and no ts-morph", () => {
    const dir = project(
      'const kinds = p.getSourceFiles().flatMap((f) => f.getStatements().map((s) => s.getKindName()))\n' +
        "if (kinds.join() !== 'VariableStatement') throw new Error(kinds.join())\n\n" +
        "export default [modules(p).that().resideInFolder('**/src/**').should().notImportFrom('**/nothing/**').rule({ id: 'demo/none' })]\n",
    )
    expect(checked(dir)).toEqual({
      status: 0,
      loaded: { tsMorph: false, carried: false, minimatch: false, typescript: true },
    })
  })

  it('with ts-morph hoisted beside it, as npm installs it, a run that reads nodes loads no ts-morph', () => {
    const dir = project(
      'const kinds = p.getSourceFiles().flatMap((f) => f.getStatements().map((s) => s.getKind()))\n' +
        `if (kinds.join() !== '${String(SyntaxKind.VariableStatement)}') throw new Error(kinds.join())\n\n` +
        "export default [modules(p).that().resideInFolder('**/src/**').should().notImportFrom('**/nothing/**').rule({ id: 'demo/none' })]\n",
      true,
    )
    expect(checked(dir)).toEqual({
      status: 0,
      loaded: {
        tsMorph: false,
        carried: CARRIES_ANOTHER_MINOR,
        minimatch: false,
        typescript: true,
      },
    })
  })
})
