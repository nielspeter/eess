/**
 * What `eess-ts check` says of a run, where the kernel's end says it for every dialect's command.
 *
 * - The summary counts as failing only a rule with a finding left after the run's filters (bug
 *   1088): with a baseline that holds two rules' findings back and one new finding of a third, it
 *   said "3 of 3 rules failing · 1 violation".
 * - A GitHub annotation names its file from the repository's folder, which a GitHub Actions run
 *   gives as `GITHUB_WORKSPACE`, and not from the working folder (bug 1091): a project in a
 *   subfolder of its repository got annotations that pointed at no file.
 *
 * Each test sets or unsets `GITHUB_WORKSPACE` itself, so none answers otherwise on GitHub's
 * runners, where the variable is set and this checkout lies under it.
 */
import { describe, it, expect, vi, afterEach, beforeEach } from 'vitest'
import path from 'node:path'
import { ArchRuleError, collectResult } from '@nielspeter/eess'
import type { ArchViolation } from '@nielspeter/eess'
import { runCheck } from '../../src/cli/commands/check.js'
import { checkAll } from '../../src/core/check-all.js'

vi.mock('../../src/cli/load-rules.js', () => ({
  loadRuleFiles: vi.fn(),
}))
vi.mock('../../src/helpers/baseline.js', () => ({
  withBaseline: vi.fn(),
}))

import { loadRuleFiles } from '../../src/cli/load-rules.js'
import { withBaseline } from '../../src/helpers/baseline.js'

const mockLoadRuleFiles = vi.mocked(loadRuleFiles)
const mockWithBaseline = vi.mocked(withBaseline)

const here = process.cwd()

function finding(rule: string, element: string): ArchViolation {
  return {
    rule,
    element,
    file: path.join(here, 'src/service.ts'),
    line: 3,
    message: `${element} breaks ${rule}`,
    severity: 'error',
  }
}

function rules(...found: ArchViolation[][]): void {
  mockLoadRuleFiles.mockResolvedValue(
    found.map((violations) => ({ violations: () => collectResult(violations, { examined: 1 }) })),
  )
}

/** What the run writes to a stream from here on, each write as it was made. */
function captured(stream: NodeJS.WriteStream): string[] {
  const said: string[] = []
  vi.spyOn(stream, 'write').mockImplementation((chunk: string | Uint8Array): boolean => {
    said.push(String(chunk))
    return true
  })
  return said
}

const args = { ruleFiles: ['rules.ts'], changed: false, base: 'main' }
let workspace: string | undefined

beforeEach(() => {
  workspace = process.env['GITHUB_WORKSPACE']
})

afterEach(() => {
  vi.restoreAllMocks()
  process.exitCode = undefined
  if (workspace === undefined) delete process.env['GITHUB_WORKSPACE']
  else process.env['GITHUB_WORKSPACE'] = workspace
})

describe('the summary of a run with a baseline (bug 1088)', () => {
  const old = [[finding('a', 'Known')], [finding('b', 'Known')]]
  const holdsBackTheKnown = (): void => {
    mockWithBaseline.mockReturnValue({
      filterNew: (vs: ArchViolation[]) => vs.filter((x) => x.element !== 'Known'),
    } as unknown as ReturnType<typeof withBaseline>)
  }

  it('counts two of three rules failing where nothing is held back', async () => {
    const stderr = captured(process.stderr)
    rules(...old, [])
    expect(await runCheck({ ...args, format: 'terminal' })).toBe(2)
    expect(stderr.join('')).toContain(
      '✗ eess-ts — 3 rules across 1 file · 2 of 3 rules failing · 2 violations (',
    )
  })

  it('says none is failing where every finding is held back', async () => {
    const stderr = captured(process.stderr)
    holdsBackTheKnown()
    rules(...old, [])
    expect(await runCheck({ ...args, format: 'terminal', baseline: 'baseline.json' })).toBe(0)
    expect(stderr.join('')).toContain('✓ eess-ts — 3 rules across 1 file · 0 failing (')
  })

  it('counts one of three rules failing where two are held back and one finding is new', async () => {
    const stderr = captured(process.stderr)
    holdsBackTheKnown()
    rules(...old, [finding('c', 'New')])
    expect(await runCheck({ ...args, format: 'terminal', baseline: 'baseline.json' })).toBe(1)
    expect(stderr.join('')).toContain(
      '✗ eess-ts — 3 rules across 1 file · 1 of 3 rules failing · 1 violation (',
    )
  })
})

describe("a GitHub annotation's file (bug 1091)", () => {
  const annotated = async (): Promise<string> => {
    const stdout = captured(process.stdout)
    rules([finding('a', 'Service')])
    expect(await runCheck({ ...args, format: 'github' })).toBe(1)
    return stdout.join('')
  }

  it('is named from the working folder outside a GitHub Actions run, as it was', async () => {
    delete process.env['GITHUB_WORKSPACE']
    expect(await annotated()).toContain('::error file=src/service.ts,line=3,')
  })

  it('is named from the workspace where the project lies in a subfolder of it', async () => {
    process.env['GITHUB_WORKSPACE'] = path.dirname(here)
    expect(await annotated()).toContain(
      `::error file=${path.basename(here)}/src/service.ts,line=3,`,
    )
  })

  it('is named from the working folder where the workspace does not hold the file', async () => {
    process.env['GITHUB_WORKSPACE'] = path.join(here, 'elsewhere')
    expect(await annotated()).toContain('::error file=src/service.ts,line=3,')
  })

  // `checkAll` is another door than the command, and ends in the same report. The recorded host
  // case that showed its answer with a workspace set (`checkAll-end-of-a-run`) is replayed with
  // the variable taken out, as stock's run had none: this holds the answer with it set.
  it('is named from the workspace by checkAll too, in a test of your own', () => {
    const stdout = captured(process.stdout)
    const rule = { violations: () => collectResult([finding('a', 'Service')], { examined: 1 }) }
    process.env['GITHUB_WORKSPACE'] = path.dirname(here)
    expect(() => {
      checkAll([rule], { format: 'github' })
    }).toThrow(ArchRuleError)
    expect(stdout.join('')).toContain(`::error file=${path.basename(here)}/src/service.ts,line=3,`)
    stdout.length = 0
    delete process.env['GITHUB_WORKSPACE']
    expect(() => {
      checkAll([rule], { format: 'github' })
    }).toThrow(ArchRuleError)
    expect(stdout.join('')).toContain('::error file=src/service.ts,line=3,')
  })
})
