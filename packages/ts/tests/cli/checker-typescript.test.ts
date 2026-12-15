import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0725, ADR-025 clause 6: a type read is answered by "a `Program` built from the rule's
 * tsconfig, with the `typescript` package that project resolves", and by eess-ts's own `typescript`
 * where the project resolves none. These drive the BUILT command line over a rule whose condition
 * reads a type, with `EESS_VIEW_CHECKER_LOG` set, which writes each checker's TypeScript to stderr.
 * The project's own `typescript` is a package of another version: it is eess-ts's TypeScript under
 * a version of its own, so the version the checker reports says which package it read.
 */

const PKG = path.resolve(import.meta.dirname, '../..')
const BIN = path.join(PKG, 'dist', 'cli', 'bin.js')
const OWN = createRequire(path.join(PKG, 'package.json')).resolve('typescript')
const ownManifest: unknown = createRequire(path.join(PKG, 'package.json'))(
  'typescript/package.json',
)
const OWN_VERSION =
  typeof ownManifest === 'object' && ownManifest !== null && 'version' in ownManifest
    ? String(ownManifest.version)
    : '(no version)'
const FIXTURE_VERSION = '5.9.3-eess-0725'
const TS_MORPH_MANIFEST = createRequire(path.join(PKG, 'package.json')).resolve(
  'ts-morph/package.json',
)
const tmpDirs: string[] = []

const RULES = `import { project, classes, defineCondition, createViolation } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

const typed = defineCondition('reads a type', (cs, ctx) =>
  cs.map((c) => createViolation(c, c.getName() + ' ' + c.getProperties().map((x) => x.getType().getText()).join(','), ctx)),
)

export default [classes(p).should().satisfy(typed).rule({ id: 'demo/typed' })]
`

/**
 * A project whose own \`typescript\` is \`ownTypescript\`: \`readable\` (eess-ts's under another version),
 * \`unreadable\` (kinds of its own and no compiler API), \`ts7\` (only a version, as TypeScript 7's
 * package exports), or \`none\`; \`tsMorph\` puts the ts-morph eess-ts's tests resolve beside it.
 */
function project(
  ownTypescript: 'readable' | 'unreadable' | 'ts7' | 'none',
  rules = RULES,
  tsMorph = false,
): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-checker-ts-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(path.join(dir, 'src', 'a.ts'), '// lead\nexport class A {\n  x = 1\n}\n')
  fs.writeFileSync(path.join(dir, 'arch.rules.ts'), rules)
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(PKG, path.join(scope, 'eess-ts'))
  if (ownTypescript !== 'none') {
    const ts = path.join(dir, 'node_modules', 'typescript')
    fs.mkdirSync(ts)
    fs.writeFileSync(
      path.join(ts, 'package.json'),
      JSON.stringify({ name: 'typescript', version: FIXTURE_VERSION, main: 'index.cjs' }),
    )
    // An unreadable one has a version and kinds, and no compiler API (as a TypeScript without the
    // JavaScript API would): eess-ts's checker cannot read types with it.
    fs.writeFileSync(
      path.join(ts, 'index.cjs'),
      ownTypescript === 'readable'
        ? `module.exports = { ...require(${JSON.stringify(OWN)}), version: ${JSON.stringify(FIXTURE_VERSION)} }\n`
        : ownTypescript === 'ts7'
          ? "module.exports = { version: '7.0.0-eess-0734', versionMajorMinor: '7.0' }\n"
          : // Its kinds are its own numbers (each 1000 past eess-ts's), so a kind written in another
            // TypeScript's numbering shows (bug 0734, the audit's E1).
            `const real = require(${JSON.stringify(OWN)})\n` +
            `const SyntaxKind = {}\n` +
            `for (const [k, v] of Object.entries(real.SyntaxKind)) if (typeof v === 'number') { SyntaxKind[k] = v + 1000; SyntaxKind[v + 1000] = k }\n` +
            `module.exports = { version: '7.0.0-eess-0725', versionMajorMinor: '7.0', SyntaxKind }\n`,
    )
  }
  if (tsMorph)
    fs.symlinkSync(path.dirname(TS_MORPH_MANIFEST), path.join(dir, 'node_modules', 'ts-morph'))
  return dir
}

/** The checkers the run built, as `EESS_VIEW_CHECKER_LOG` reports them. */
function checked(dir: string): { status: number | null; stdout: string; stderr: string } {
  const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.ts', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, EESS_VIEW_CHECKER_LOG: '1', NO_COLOR: '1' },
  })
  return { status: r.status, stdout: r.stdout, stderr: r.stderr }
}

function checkers(dir: string): string[] {
  const r = checked(dir)
  expect(r.stdout).toContain('A number')
  return r.stderr.split('\n').filter((l) => l.startsWith('[eess-view] TypeScript'))
}

afterEach(() => {
  for (const d of tmpDirs.splice(0)) fs.rmSync(d, { recursive: true, force: true })
})

describe("the checker reads with the project's own TypeScript (bug 0725)", () => {
  it('a type read is answered by the typescript package the project of the rule resolves', () => {
    const dir = project('readable')
    const lines = checkers(dir)
    expect(lines).toHaveLength(1)
    expect(lines[0]).toContain(`TypeScript ${FIXTURE_VERSION} (the project's,`)
    expect(lines[0]).toContain(path.join(dir, 'node_modules', 'typescript'))
  })

  it('a project that resolves no typescript is answered by eess-ts its own', () => {
    const dir = project('none')
    const lines = checkers(dir)
    expect(lines).toHaveLength(1)
    expect(lines[0]).toContain(`TypeScript ${OWN_VERSION} (eess-ts's own,`)
  })

  it('a project typescript the checker cannot read refuses the type read by name, with its remedy', () => {
    const dir = project('unreadable')
    const r = checked(dir)
    expect(r.status).toBe(1)
    const said = r.stdout + r.stderr
    expect(said).toContain("is not one eess-ts's checker can read: it lacks createProgram")
    expect(said).toContain('give that project a `typescript` that has the API')
    expect(said).not.toContain('This rule file could not be evaluated')
  })

  it("a rule that reads only nodes runs where the project's typescript cannot be read", () => {
    const nodes = RULES.replace(
      "c.getName() + ' ' + c.getProperties().map((x) => x.getType().getText()).join(',')",
      "c.getName() + ' ' + c.getKindName() + ' ' + String(c.getKind() === ts.SyntaxKind.ClassDeclaration) + ' ' + String(c.getLeadingCommentRanges()[0]?.getKind() === ts.SyntaxKind.SingleLineCommentTrivia)",
    ).replace(
      "from '@nielspeter/eess-ts'\n",
      "from '@nielspeter/eess-ts'\nimport ts from 'typescript'\n",
    )
    expect(nodes).not.toBe(RULES)
    const r = checked(project('unreadable', nodes))
    // The kinds (a node's and a comment's) are the project's TypeScript's numbers, with no ts-morph to
    // number them, never eess-ts's.
    expect(r.stdout).toContain('A ClassDeclaration true true')
    expect(r.status).toBe(1)
  })

  it('a rule that reads only nodes runs on TypeScript 7 with a ts-morph, by its numbers', () => {
    const nodes = RULES.replace(
      "c.getName() + ' ' + c.getProperties().map((x) => x.getType().getText()).join(',')",
      "c.getName() + ' ' + c.getKindName() + ' ' + String(c.getKind() === SyntaxKind.ClassDeclaration) + ' ' + String(c.getLeadingCommentRanges()[0]?.getKind() === SyntaxKind.SingleLineCommentTrivia)",
    ).replace(
      "from '@nielspeter/eess-ts'\n",
      "from '@nielspeter/eess-ts'\nimport { SyntaxKind } from 'ts-morph'\n",
    )
    expect(nodes).not.toBe(RULES)
    const r = checked(project('ts7', nodes, true))
    expect(r.stdout).toContain('A ClassDeclaration true true')
    expect(r.stdout + r.stderr).not.toContain('numbers no kinds')
  })

  it('a rule that reads nodes on TypeScript 7 with no ts-morph is refused by name, with its remedy', () => {
    const nodes = RULES.replace(
      "c.getName() + ' ' + c.getProperties().map((x) => x.getType().getText()).join(',')",
      "c.getName() + ' ' + String(c.getKind())",
    )
    expect(nodes).not.toBe(RULES)
    const r = checked(project('ts7', nodes))
    expect(r.status).not.toBe(0)
    const said = r.stdout + r.stderr
    expect(said).toContain('numbers no kinds (it has no `SyntaxKind`), and no ts-morph resolves')
    expect(said).toContain("Fix: add `ts-morph` to the project's devDependencies")
    expect(said).not.toContain('A 2')
  })
})
