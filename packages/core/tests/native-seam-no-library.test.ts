// Finding 6109: where no library eess can use loads, every rule fails, and the refusal says what
// happened and what to do: the platforms the release ships the library for, the optional
// dependency it comes in, and the guide that says how to check an install. It names no record the
// user cannot read. Here `@nielspeter/eess-binding` is not installed: requiring it throws, as Node's
// resolver does for a missing package.
import { describe, expect, it, vi } from 'vitest'
import type * as NodeModule from 'node:module'

vi.mock('node:module', async (importOriginal) => {
  const actual = await importOriginal<typeof NodeModule>()
  return {
    ...actual,
    createRequire: (url: string | URL) => {
      const required = actual.createRequire(url)
      return Object.assign((id: string): unknown => {
        if (id === '@nielspeter/eess-binding') {
          throw new Error(`Cannot find module '${id}'\nRequire stack:\n- ${String(url)}`)
        }
        return required(id)
      }, required)
    },
  }
})

const { decline } = await import('../src/native-seam.js')
const { reportViolations } = await import('../src/report.js')
const { collectResult } = await import('../src/collect-result.js')
const { ArchConfigError } = await import('../src/errors.js')

const thrown = (run: () => unknown): Error => {
  try {
    run()
  } catch (error) {
    if (error instanceof Error) return error
    throw error
  }
  throw new Error('nothing was thrown')
}

describe('the refusal where no library loads (finding 6109)', () => {
  it('says what happened, the platforms the release ships, and what to do', () => {
    const receipt = collectResult(
      [{ rule: 'r', ruleId: 'r/one', element: 'e', file: 'f.ts', line: 1, message: 'm' }],
      { examined: 1 },
    )
    const error = thrown(() => reportViolations(receipt))
    expect(error).toBeInstanceOf(ArchConfigError)
    expect(error.message.split('\n')).toEqual([
      expect.stringMatching(
        /^eess-native found no native library it can use \(no-binary-for-this-platform\): Cannot find module '@nielspeter\/eess-binding'$/,
      ),
      'eess judges rules only with its native library, and no library it can use loaded here.',
      '@nielspeter/eess-binding installs it, as an optional dependency, for Linux on x64 and arm64 (glibc) and macOS on arm64.',
      'Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).',
      'See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library',
    ])
  })

  it('names no record and no prototype in any refusal', () => {
    for (const reason of ['no-binary-for-this-platform', 'rule-kind-not-ported']) {
      const error = thrown(() => decline('eess', 'subject()', reason, 'why'))
      expect(error.message).not.toMatch(/ADR-|prototype/)
    }
    expect(thrown(() => decline('eess', 'subject()', 'rule-kind-not-ported', 'why')).message).toBe(
      'eess-native declined rule "subject()" (rule-kind-not-ported): why\nNo JavaScript engine answers in its place.',
    )
  })

  it('names a source file that cannot be read by its own reason, and speaks of no other engine (bug 0910)', () => {
    const said =
      'eess-native declined rule "subject()" (source-file-not-read): /p/tsconfig.json: why\nFix: this.'
    // An engine's answer says why in one text, which opens with the reason.
    const answered = 'source-file-not-read: /p/tsconfig.json: why\nFix: this.'
    expect(
      thrown(() => decline('eess', 'subject()', 'rule-kind-not-ported', answered)).message,
    ).toBe(said)
    const named = '/p/tsconfig.json: why\nFix: this.'
    expect(thrown(() => decline('eess', 'subject()', 'source-file-not-read', named)).message).toBe(
      said,
    )
  })
})
