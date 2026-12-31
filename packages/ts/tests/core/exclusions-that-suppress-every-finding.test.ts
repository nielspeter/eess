/**
 * Bug 0233: an exclusion that suppresses every violation a rule produced is a
 * configuration finding, not a silence — unless the rule declares it with
 * `.expectAllExcluded()`, as an empty selection is declared with
 * `.expectEmpty()`. The finding is unsuppressable, and `silent()` does not quiet
 * it. Exclusions that leave a violation, or a rule that found none, say nothing
 * of the kind.
 *
 * The fixture's one abstract class is `BaseService`, so `notExist()` over
 * `areAbstract()` produces exactly one violation.
 */
import { describe, it, expect, vi, afterEach } from 'vitest'
import { Project } from 'ts-morph'
import path from 'node:path'
import { classes } from '../../src/builders/class-rule-builder.js'
import { ArchRuleError, silent } from '@nielspeter/eess'
import type { ArchProject } from '../../src/core/project.js'

const tsconfig = path.resolve(import.meta.dirname, '../fixtures/poc/tsconfig.json')
function loadPocProject(): ArchProject {
  const tsMorphProject = new Project({ tsConfigFilePath: tsconfig })
  return {
    tsConfigPath: tsconfig,
    _project: tsMorphProject,
    getSourceFiles: () => tsMorphProject.getSourceFiles(),
  }
}
const p = loadPocProject()
const abstracts = () => classes(p).that().areAbstract().should().notExist()

afterEach(() => vi.restoreAllMocks())

const FOUND =
  /this rule found 1 violation\(s\) and its \.excluding\(\) suppressed every one of them/

describe('exclusions that suppress every finding (bug 0233)', () => {
  it('a catch-all exclusion over a real violation fails by name, unsuppressable', () => {
    vi.spyOn(process.stderr, 'write').mockReturnValue(true)
    const found = abstracts().excluding(/.*/).rule({ id: 't/all-excluded' }).violations()
    expect(found).toHaveLength(1)
    expect(found[0]?.ruleId).toBe('t/all-excluded')
    expect(found[0]?.message).toMatch(FOUND)
    expect(found[0]?.message).toContain('.expectAllExcluded()')
    expect(found[0]?.bypassFilters).toBe(true)
    expect(() => abstracts().excluding(/.*/).check()).toThrow(ArchRuleError)
  })

  it('silent() does not quiet it', () => {
    vi.spyOn(process.stderr, 'write').mockReturnValue(true)
    const found = abstracts().excluding(silent('BaseService', 'a base class')).violations()
    expect(found.map((v) => v.message)).toEqual([expect.stringMatching(FOUND)])
  })

  it('.expectAllExcluded() declares it, and the rule passes', () => {
    vi.spyOn(process.stderr, 'write').mockReturnValue(true)
    expect(abstracts().excluding('BaseService').expectAllExcluded().violations()).toHaveLength(0)
    expect(() => abstracts().excluding(/.*/).expectAllExcluded().check()).not.toThrow()
  })

  it('an exclusion that leaves a violation, or a rule that found none, says nothing of it', () => {
    vi.spyOn(process.stderr, 'write').mockReturnValue(true)
    const left = abstracts().excluding('NotAClass').violations()
    // The entry that matches nothing is a finding of its own (ADR-028 clause 6), and not this one.
    expect(left.map((v) => v.element)).toEqual(['BaseService', "'NotAClass'"])
    expect(left.some((v) => FOUND.test(v.message))).toBe(false)
    const none = classes(p)
      .that()
      .haveNameMatching(/^NoSuchClassAnywhere$/)
      .should()
      .notExist()
      .excluding('BaseService')
      .violations()
    expect(none.some((v) => FOUND.test(v.message))).toBe(false)
  })
})
