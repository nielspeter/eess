import path from 'node:path'
import { describe, it, expect, vi, onTestFinished } from 'vitest'
import { Project } from 'ts-morph'
import { modules } from '../../src/index.js'
import { ArchRuleError } from '@nielspeter/eess'
import type { ArchProject } from '../../src/core/project.js'

const fixturesDir = path.resolve(import.meta.dirname, '../fixtures/modules')
const tsconfigPath = path.join(fixturesDir, 'tsconfig.json')

function loadProject(): ArchProject {
  const tsMorphProject = new Project({ tsConfigFilePath: tsconfigPath })
  return {
    tsConfigPath: tsconfigPath,
    _project: tsMorphProject,
    getSourceFiles: () => tsMorphProject.getSourceFiles(),
  }
}
const p = loadProject()

/** A rule that can never have subjects, so it produces a config finding. */
const vacuous = () =>
  modules(p)
    .that()
    .resideInFolder('**/nowhere-at-all/**')
    .expectNonEmpty()
    .should()
    .notHaveDefaultExport()

/** A rule with real subjects and a real violation. */
const violating = () =>
  modules(p).that().resideInFolder('**/bad/**').should().notHaveAliasedImports()

function silenceWarnings(): string[] {
  const written: string[] = []
  // `process.stderr.write`, not `console.warn`: bug 0024 moved every
  // library-originated message onto the one channel that survives a passing test
  // under vitest's default reporter.
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    written.push(String(chunk))
    return true
  })
  onTestFinished(() => {
    spy.mockRestore()
  })
  return written
}

describe('.warn()', () => {
  it('throws for a configuration finding', () => {
    silenceWarnings()
    expect(() => {
      vacuous().warn()
    }).toThrow(ArchRuleError)
  })

  it('still does not throw for ordinary violations', () => {
    // The contract that must survive: `.warn()` is advisory for violations.
    // Only the finding that the rule cannot fire is exempt.
    const logged = silenceWarnings()
    expect(() => {
      violating().warn()
    }).not.toThrow()
    expect(logged.join('')).not.toBe('')
  })

  it('throws carrying ONLY the configuration findings', () => {
    // An error carrying every warn-level violation alongside would make R3's
    // "these findings are true" false for most of its entries, and recreate
    // the noise problem in the release that fixes it.
    silenceWarnings()
    try {
      modules(p)
        .that()
        .resideInFolder('**/nowhere-at-all/**')
        .expectNonEmpty()
        .should()
        .notHaveDefaultExport()
        .warn()
      expect.unreachable('should have thrown')
    } catch (error) {
      expect(error).toBeInstanceOf(ArchRuleError)
      if (error instanceof ArchRuleError) {
        expect(error.violations).toHaveLength(1)
        expect(error.violations.every((v) => v.bypassFilters === true)).toBe(true)
        // Severity `error`, on the WARN path. This is the only place the
        // `stampSeverity` floor is observable: `check()` stamps 'error'
        // anyway, so without this assertion that floor can be deleted with
        // the suite green — and the finding would be carried, and reported,
        // as advice.
        expect(error.violations[0]?.severity).toBe('error')
      }
    }
  })

  it('logs the ordinary violations before throwing', () => {
    // Both kinds in one rule: the reader still gets the advisory output on the
    // surface they chose, and only the config finding reaches the error.
    const logged = silenceWarnings()
    try {
      modules(p)
        .that()
        .resideInFolder('**/nowhere-at-all/**')
        .expectNonEmpty()
        .should()
        .notHaveDefaultExport()
        .warn()
    } catch {
      // expected
    }
    // R3b (plan 0074) supersedes this: the selector is STATICALLY dead, so the glob gate reports it before the runtime empty-selection check ever runs. Strictly stronger — "can never match" implies "matched nothing" — and reporting both would be one fact twice, which is bug 0031's shape.
    expect(logged.join('')).toContain('can never match anything in this project')
  })
})

describe('the aliases inherit it', () => {
  it('.severity("warn") throws too — it literally calls .warn()', () => {
    silenceWarnings()
    expect(() => {
      vacuous().severity('warn')
    }).toThrow(ArchRuleError)
  })

  it('.asSeverity("warn") cannot downgrade the finding on the check path', () => {
    silenceWarnings()
    try {
      vacuous().asSeverity('warn').check()
      expect.unreachable('should have thrown')
    } catch (error) {
      expect(error).toBeInstanceOf(ArchRuleError)
      if (error instanceof ArchRuleError) {
        expect(error.violations[0]?.severity).toBe('error')
      }
    }
  })

  it('.asSeverity("warn") cannot downgrade it on the .violations() path either', () => {
    // The second stamping site. `.violations()` overwrites severity
    // unconditionally, so it needed the floor independently of the
    // `?? severity` path.
    const found = vacuous().asSeverity('warn').violations()
    expect(found).toHaveLength(1)
    expect(found[0]?.severity).toBe('error')
  })

  it('an ordinary violation IS still downgraded by .asSeverity("warn")', () => {
    // Guard the guard: a floor that flooring everything would pass the tests
    // above while breaking the feature.
    const found = violating().asSeverity('warn').violations()
    expect(found.length).toBeGreaterThan(0)
    expect(found.every((v) => v.severity === 'warn')).toBe(true)
  })
})
