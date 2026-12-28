import { afterEach, describe, expect, it, vi } from 'vitest'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ArchRuleError, finishPreset, mergeCollectResults } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import { call, checkAll, functions, project } from '../../src/index.js'

/**
 * ADR-028: a waiver comment that names a rule and waives nothing is a finding of that rule, an
 * error, in every file its project read. A rule checked alone is taken as the only holder of its
 * id; where the whole run is seen (`checkAll`, a preset's end, a command's), a waiver that any rule
 * of that id spent is in use.
 */

const ID = 'demo/no-eval'
const LEFT_OVER = `// eess-exclude ${ID}: eval was called here once\nexport const x = 1\n`
const IN_USE = `// eess-exclude ${ID}: the tools may\nexport const run = () => eval('1')\n`

const created: string[] = []

afterEach(() => {
  resetCommentSuppression()
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** A project of `files` (by path from its folder), a dependency's among them where one is given. */
function app(files: Readonly<Record<string, string>>): { tsconfig: string; dir: string } {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-waives-nothing-')))
  created.push(dir)
  for (const [name, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true })
    fs.writeFileSync(path.join(dir, name), text)
  }
  const tsconfig = path.join(dir, 'tsconfig.json')
  // The dependency's folder is named: TypeScript's `**` goes into no `node_modules`.
  const include = ['src/**/*.ts', 'tools/**/*.ts', 'node_modules/dep/**/*.ts']
  const config = { compilerOptions: { strict: true }, include, exclude: [] }
  fs.writeFileSync(tsconfig, JSON.stringify(config))
  return { tsconfig, dir }
}

/** No function of the folder `folder` calls `eval`, under `ID`. */
function noEval(tsconfig: string, folder: string) {
  return functions(project(tsconfig))
    .that()
    .resideInFolder(`**/${folder}`)
    .should()
    .notContain(call('eval'))
    .rule({ id: ID })
}

/** Each finding `run` throws, as `<file from dir>:<line> <the message's first words>`. */
function thrown(dir: string, run: () => void): string[] {
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
  try {
    run()
    return []
  } catch (err) {
    if (!(err instanceof ArchRuleError)) throw err
    return err.violations.map(
      (v) => `${path.relative(dir, v.file)}:${String(v.line)} ${v.message.split(':')[0] ?? ''}`,
    )
  } finally {
    spy.mockRestore()
  }
}

const WAIVES_NOTHING = 'This waiver waives nothing'

describe('a waiver comment that waives nothing is an error of its rule (ADR-028)', () => {
  it('in a file where the rule finds nothing, whether or not the rule selects that file', () => {
    const { tsconfig, dir } = app({
      'src/clean.ts': LEFT_OVER,
      'src/f.ts': 'export function f(): void {}\n',
      'tools/not-selected.ts': LEFT_OVER,
    })
    const each = [`src/clean.ts:1 ${WAIVES_NOTHING}`, `tools/not-selected.ts:1 ${WAIVES_NOTHING}`]
    expect(thrown(dir, () => noEval(tsconfig, 'src').check())).toEqual(each)
    // `.warn()` cannot soften it.
    expect(thrown(dir, () => noEval(tsconfig, 'src').warn())).toEqual(each)
  })

  it("not in a dependency's source, which the project's author cannot edit", () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'node_modules/dep/index.ts': LEFT_OVER,
    })
    expect(thrown(dir, () => noEval(tsconfig, 'src').check())).toEqual([])
    // The file is one of the project's all the same, or this would show nothing.
    const read = project(tsconfig)
      .getSourceFiles()
      .map((f) => path.relative(dir, f.getFilePath()))
    expect(read).toContain('node_modules/dep/index.ts')
  })

  it('a rule checked alone is taken as the only one of its id, and says what to do where it is not', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'tools/b.ts': IN_USE,
    })
    // The rule whose waiver it is spends it; the other, alone, cannot know that.
    expect(thrown(dir, () => noEval(tsconfig, 'tools').check())).toEqual([])
    expect(thrown(dir, () => noEval(tsconfig, 'src').check())).toEqual([
      `tools/b.ts:1 ${WAIVES_NOTHING}`,
    ])
    const [found] = noEval(tsconfig, 'src').violations()
    expect(found?.suggestion).toContain(
      `If another rule shares the id '${ID}' and this waiver is its, check the two together ` +
        '(`checkAll()`, one rule file under a command, a preset) or give each an id of its own.',
    )
  })

  it('where the whole run is seen, a waiver that a rule of its id spent is in use, whichever is judged first', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'tools/b.ts': IN_USE,
    })
    const halves = [noEval(tsconfig, 'src'), noEval(tsconfig, 'tools')]
    for (const rules of [halves, [...halves].reverse()]) {
      expect(
        thrown(dir, () => {
          checkAll(rules)
        }),
      ).toEqual([])
      resetCommentSuppression()
      // The door a gate script has: its rules' receipts, merged and finished as a preset is.
      expect(
        thrown(dir, () => {
          finishPreset(mergeCollectResults(rules.map((r) => r.violations())))
        }),
      ).toEqual([])
    }
  })

  it('…and one that none of them spent is one error of the run, not one of each', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': `export function f(): void {}\n${LEFT_OVER}`,
      'tools/b.ts': IN_USE,
    })
    const halves = [noEval(tsconfig, 'src'), noEval(tsconfig, 'tools')]
    expect(
      thrown(dir, () => {
        checkAll(halves)
      }),
    ).toEqual([`src/f.ts:2 ${WAIVES_NOTHING}`])
  })
})
