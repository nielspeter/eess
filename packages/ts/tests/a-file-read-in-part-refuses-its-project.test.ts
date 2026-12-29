import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { call, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bugs 1163 and 1169: the parser says that it gave up only where it hands back nothing. It also stopped at a
 * character it does not know and handed back the statements before it, made a comment of `<!--`, and dropped
 * code TypeScript's parser reads, so a call after such a place was judged by no rule, and the run was green.
 * A file is read whole now, or its project is refused by the line.
 */
const HIDDEN = "eval('1')"
/** Each hides {@link HIDDEN} from the parser, on the line named. */
const CUT: Record<string, [text: string, line: number]> = {
  'a stray #': [`run()\n# \n${HIDDEN}\n`, 2],
  'a control character': [`run()\n\u0001\n${HIDDEN}\n`, 2],
  'a NUL between two statements': [`run();\0${HIDDEN}\n`, 1],
  'bytes that are no UTF-8 between two statements': [`run()\n\ufffd\n${HIDDEN}\n`, 2],
  'an empty line before a #! line': [`\n#!/usr/bin/env node\n${HIDDEN}\n`, 2],
  'a string nobody closed at the end': [`run()\n'open ${HIDDEN}\n`, 2],
  'an opening HTML comment': [`const n = 5, a = [1]\nconst r = n\n<!--a[${HIDDEN}]\n`, 3],
  'a closing HTML comment': [`run()\n--> ${HIDDEN}\n`, 2],
  'a second class after extends': [`class B {}\nclass A extends B, ${HIDDEN} {}\n`, 2],
  'a second extends': [`class B {}\nclass A extends B extends ${HIDDEN} {}\n`, 2],
  'a = in an object': [`run()\nrun({ b = ${HIDDEN} })\n`, 2],
  'a decorator before export {}': [`const x = 1\n@dec(${HIDDEN}) export { x }\n`, 2],
  'a decorator before export *': [`run()\n@dec(${HIDDEN}) export * from 'library'\n`, 2],
  'a decorator before an exported function': [`run()\n@dec(${HIDDEN}) export function f() {}\n`, 2],
  'a decorator on a static block': [`class A {\n  @dec(${HIDDEN}) static {}\n}\n`, 2],
}

/** Files TypeScript reads whole, with the lines the call stands on. */
const WHOLE: Record<string, [text: string, lines: number[]]> = {
  'a byte order mark before a #! line': [
    `\ufeff#!/usr/bin/env node\n${HIDDEN}\nrun()\n${HIDDEN}\n`,
    [2, 4],
  ],
  'a decorator before an exported class': [`run()\n@dec(${HIDDEN}) export class A {}\n`, [2]],
  'a decorator before a default class': [`run()\n@dec(${HIDDEN}) export default class {}\n`, [2]],
  'two decorators and comments': [
    `@dec(1) // a\n@dec(${HIDDEN}) /* b */ export /* c */ class A {}\n${HIDDEN}\n`,
    [2, 3],
  ],
  'a decorator after export': [`export @dec(${HIDDEN}) class A {}\n`, [1]],
  'an error that leaves nothing out': [`return ${HIDDEN}\n`, [1]],
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1169-'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

let made = 0
/** A project of `files`, of which its tsconfig takes in `config`. */
function write(files: Record<string, string | Uint8Array>, config: object): string {
  const at = join(dir, String(made++))
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(at, file)), { recursive: true })
    writeFileSync(join(at, file), text)
  }
  const compilerOptions = { allowJs: true, module: 'esnext', moduleResolution: 'bundler' }
  writeFileSync(join(at, 'tsconfig.json'), JSON.stringify({ compilerOptions, ...config }))
  return join(at, 'tsconfig.json')
}

/** The lines `eval` is called on, or why the project is refused. */
function judged(tsconfig: string): number[] | string {
  try {
    const found = modules(project(tsconfig)).should().notContain(call('eval')).violations()
    return found.map((v) => Number(/ at line (\d+)$/.exec(v.message)?.[1] ?? v.line))
  } catch (error) {
    return error instanceof Error ? error.message : String(error)
  }
}
const inSrc = { include: ['src'] }

describe.each(['ts', 'js'])('a .%s file', (extension) => {
  it.each(Object.entries(CUT))('with %s refuses its project, by the line', (_, [text, line]) => {
    const refusal = judged(write({ [`src/a.${extension}`]: text }, inSrc))
    expect(refusal).toContain('source-file-not-read')
    expect(refusal).toContain(`/src/a.${extension}:${String(line)}: `)
  })

  it.each(Object.entries(WHOLE))('with %s is judged', (_, [text, lines]) => {
    expect(judged(write({ [`src/a.${extension}`]: text }, inSrc))).toEqual(lines)
  })
})

it('a file in UTF-16 refuses its project, and is told what to save it as', () => {
  const text = Buffer.from(`\ufeff${HIDDEN}\n`, 'utf16le')
  const refusal = judged(write({ 'src/a.ts': text }, inSrc))
  expect(refusal).toMatch(/\/src\/a\.ts:1: the file is written in UTF-16.* Save it as UTF-8\n/)
})

it.each([
  {
    mark: '<!--',
    says: 'Write `//` before it if it is a comment, `< !--` if it is code',
    marked: `b\n<!--a[${HIDDEN}]\n`,
    comment: `b\n// <!--a[${HIDDEN}]\n`,
    code: `b\n< !--a[${HIDDEN}]\n`,
  },
  {
    mark: '-->',
    says: 'Write `//` before it, or move `--` to the line above',
    marked: `b\n--> ${HIDDEN}\n`,
    comment: `b\n// --> ${HIDDEN}\n`,
    code: `b--\n> ${HIDDEN}\n`,
  },
])('$mark is refused with what to write, and each way it names is judged', (row) => {
  const of = (text: string) => judged(write({ 'src/a.ts': `let a = [1], b = 0\n${text}` }, inSrc))
  expect(of(row.marked)).toContain(`${row.says}\n`)
  expect(of(row.comment)).toEqual([])
  expect(of(row.code)).toEqual([3])
})

describe.each(['src/X.TS', 'bin/cli'])('a file a tsconfig names as %s', (name) => {
  const named = { files: [name] }

  it('is judged where it is whole', () => {
    expect(judged(write({ [name]: `run()\nconst a = <any>${HIDDEN}\n` }, named))).toEqual([2])
  })

  it('refuses its project where it is not, and `exclude` is no way out', () => {
    const refusal = judged(write({ [name]: `const = 1\n${HIDDEN}\n` }, named))
    expect(refusal).toContain(`/${name}:1: `)
    expect(refusal).toContain('by taking it out of `files` in ')
    expect(refusal).not.toContain('`exclude`')
  })
})
