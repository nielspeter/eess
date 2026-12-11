import { refusedAsJavaScriptRefuses } from '../string-pattern.js'
import { notJudgedByTheEngine } from '../core/native-hooks.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeSteps } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import { RuleBuilder } from '../core/rule-builder.js'
import type { ArchProject } from '../core/project.js'
import type { ExpressionMatcher } from '../helpers/matchers.js'

// Identity predicates (plan 0003)

// Class-specific predicates (this plan)

// Structural conditions (plan 0004)

// Class-specific conditions (this plan)

import type { TypeMatcher } from '../helpers/type-matchers.js'
import {
  haveNameMatching as conditionHaveNameMatching,
  resideInFile as conditionResideInFile,
  resideInFolder as conditionResideInFolder,
  beExported as conditionBeExported,
  notExist as conditionNotExist,
} from '../conditions/structural.js'
import {
  haveNameMatching as identityHaveNameMatching,
  haveNameStartingWith as identityHaveNameStartingWith,
  haveNameEndingWith as identityHaveNameEndingWith,
  resideInFile as predicateResideInFile,
  resideInFolder as predicateResideInFolder,
  areExported as identityAreExported,
  areNotExported as identityAreNotExported,
} from '../predicates/identity.js'
import {
  shouldExtend as conditionExtend,
  shouldImplement as conditionImplement,
  shouldHaveMethodNamed as conditionHaveMethodNamed,
  shouldNotHaveMethodMatching as conditionNotHaveMethodMatching,
  acceptParameterOfType as conditionAcceptParameterOfType,
  notAcceptParameterOfType as conditionNotAcceptParameterOfType,
} from '../conditions/class.js'
import {
  extend as predicateExtend,
  implement as predicateImplement,
  haveDecorator as predicateHaveDecorator,
  haveDecoratorMatching as predicateHaveDecoratorMatching,
  areAbstract as predicateAreAbstract,
  haveMethodNamed as predicateHaveMethodNamed,
  haveMethodMatching as predicateHaveMethodMatching,
  havePropertyNamed as predicateHavePropertyNamed,
} from '../predicates/class.js'
import {
  havePropertyNamed as memberHavePropertyNamed,
  notHavePropertyNamed as memberNotHavePropertyNamed,
  havePropertyMatching as memberHavePropertyMatching,
  notHavePropertyMatching as memberNotHavePropertyMatching,
  haveOnlyReadonlyProperties as memberHaveOnlyReadonlyProperties,
  maxProperties as memberMaxProperties,
} from '../conditions/members.js'
import {
  classContain,
  classNotContain,
  classUseInsteadOf,
  classNotHaveEmptyBody,
} from '../conditions/body-analysis.js'

// Member property conditions (plan 0030)

export class ClassRuleBuilder extends RuleBuilder<ClassDeclaration> {
  constructor(project: ArchProject) {
    super(project)
  }

  protected getElements(): ClassDeclaration[] {
    return notJudgedByTheEngine('ClassRuleBuilder.getElements()')
  }

  // --- Identity predicate methods (plan 0003) ---

  /**
   * After `.that()`: filter classes whose name matches the pattern.
   * After `.should()`: assert matched classes have names matching the pattern.
   */
  haveNameMatching(pattern: RegExp | string): this {
    refusedAsJavaScriptRefuses(pattern)
    const regex = typeof pattern === 'string' ? new RegExp(pattern) : pattern
    return this.dualUse(conditionHaveNameMatching(regex), identityHaveNameMatching(pattern))
  }

  /**
   * Narrows the selection to classes that have a name starting with `prefix`.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  haveNameStartingWith(prefix: string): this {
    return this.addPredicate(identityHaveNameStartingWith(prefix))
  }

  /**
   * Narrows the selection to classes that have a name ending with `suffix`.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  haveNameEndingWith(suffix: string): this {
    return this.addPredicate(identityHaveNameEndingWith(suffix))
  }

  /**
   * After `.that()`: filter classes that reside in a file matching the glob.
   * After `.should()`: assert matched classes reside in a file matching the glob.
   */
  resideInFile(glob: string): this {
    return this.dualUse(conditionResideInFile(glob), predicateResideInFile(glob))
  }

  /**
   * After `.that()`: filter classes that reside in a folder matching the glob.
   * After `.should()`: assert matched classes reside in a folder matching the glob.
   */
  resideInFolder(glob: string): this {
    return this.dualUse(conditionResideInFolder(glob), predicateResideInFolder(glob))
  }

  /**
   * Narrows the selection to classes that are exported.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  areExported(): this {
    return this.addPredicate(identityAreExported())
  }

  /**
   * Narrows the selection to classes that are not exported.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  areNotExported(): this {
    return this.addPredicate(identityAreNotExported())
  }

  // --- Class-specific predicate methods ---

  /**
   * After `.that()`: filter classes that extend the given class, directly or through
   * intermediate classes (ADR-017). After `.should()`: assert matched classes extend it.
   */
  extend(className: string): this {
    return this.dualUse(conditionExtend(className), predicateExtend(className))
  }

  /**
   * After `.that()`: filter classes that implement the given interface — in their own clause,
   * an ancestor's, or through an interface that extends it (ADR-017). After `.should()`: assert
   * matched classes implement it.
   */
  implement(interfaceName: string): this {
    return this.dualUse(conditionImplement(interfaceName), predicateImplement(interfaceName))
  }

  /**
   * Narrows the selection to classes that have a decorator `name`.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  haveDecorator(name: string): this {
    return this.addPredicate(predicateHaveDecorator(name))
  }

  /**
   * Narrows the selection to classes that have a decorator matching `regex`.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  haveDecoratorMatching(regex: RegExp): this {
    return this.addPredicate(predicateHaveDecoratorMatching(regex))
  }

  /**
   * Narrows the selection to classes that are abstract.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  areAbstract(): this {
    return this.addPredicate(predicateAreAbstract())
  }

  /**
   * After `.that()`: filter classes that have a method with the given name.
   * After `.should()`: assert matched classes have a method with the given name.
   */
  haveMethodNamed(name: string): this {
    return this.dualUse(conditionHaveMethodNamed(name), predicateHaveMethodNamed(name))
  }

  /**
   * Narrows the selection to classes that have a method matching `regex`.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  haveMethodMatching(regex: RegExp): this {
    return this.addPredicate(predicateHaveMethodMatching(regex))
  }

  /**
   * Narrows the selection to classes that have a property named `name`.
   *
   * **Predicate only**, unlike the dual-use methods on this builder: it never
   * becomes an assertion. Written after `.should()` it still filters, and the
   * assertion gate reports it as a misplaced predicate rather than letting the
   * rule pass having asserted nothing.
   */
  havePropertyNamed(name: string): this {
    return this.addPredicate(predicateHavePropertyNamed(name))
  }

  // --- Structural condition methods (plan 0004) ---

  /**
   * Asserts that the selected classes are exported.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  beExported(): this {
    return this.addCondition(conditionBeExported())
  }

  /**
   * Asserts that the selected classes do not exist.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  notExist(): this {
    return this.addCondition(conditionNotExist())
  }

  // --- Class-specific condition methods ---

  /**
   * Asserts that the selected classes do not have a method matching `regex`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  shouldNotHaveMethodMatching(regex: RegExp): this {
    return this.addCondition(conditionNotHaveMethodMatching(regex))
  }

  // --- Member property condition methods (plan 0030) ---

  // "should" prefix: predicate havePropertyNamed(name) exists on this builder
  /**
   * Asserts that the selected classes have a property named by each of `names`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  shouldHavePropertyNamed(...names: string[]): this {
    return this.addCondition(memberHavePropertyNamed(...names))
  }

  /**
   * Asserts that the selected classes do not have a property named by any of `names`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  shouldNotHavePropertyNamed(...names: string[]): this {
    return this.addCondition(memberNotHavePropertyNamed(...names))
  }

  // No "should" prefix: no predicate collision (matches beExported, notExist, contain pattern)
  /**
   * Asserts that the selected classes have a property matching `pattern`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  havePropertyMatching(pattern: RegExp): this {
    return this.addCondition(memberHavePropertyMatching(pattern))
  }

  /**
   * Asserts that the selected classes do not have a property matching `pattern`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  notHavePropertyMatching(pattern: RegExp): this {
    return this.addCondition(memberNotHavePropertyMatching(pattern))
  }

  /**
   * Asserts that the selected classes have only readonly properties.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  haveOnlyReadonlyProperties(): this {
    return this.addCondition(memberHaveOnlyReadonlyProperties())
  }

  /**
   * Asserts that the selected classes have at most `max` properties.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  maxProperties(max: number): this {
    return this.addCondition(memberMaxProperties(max))
  }

  // --- Parameter type condition methods (plan 0031) ---

  /**
   * Asserts that the selected classes accept a parameter of a type matching `matcher`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  acceptParameterOfType(matcher: TypeMatcher): this {
    return this.addCondition(conditionAcceptParameterOfType(matcher))
  }

  /**
   * Asserts that the selected classes do not accept a parameter of a type matching `matcher`.
   *
   * **Condition only** — this is the assertion, so it belongs after `.should()`.
   */
  notAcceptParameterOfType(matcher: TypeMatcher): this {
    return this.addCondition(conditionNotAcceptParameterOfType(matcher))
  }

  // --- Body analysis condition methods (plan 0011) ---

  /**
   * Assert that the class body contains at least one match.
   * "Body" = the member code only — method, constructor and accessor bodies, parameter defaults,
   * property initializers and static blocks. A decorator, a computed name or a base class is
   * wiring, and cannot satisfy it (bug 0307).
   */
  contain(matcher: ExpressionMatcher): this {
    return this.addCondition(classContain(matcher))
  }

  /**
   * Assert that no code the class runs contains a match: its member code, and every decorator
   * expression, computed member name and the `extends` expression (bug 0307). Produces one
   * violation per matching node found.
   */
  notContain(matcher: ExpressionMatcher): this {
    return this.addCondition(classNotContain(matcher))
  }

  /**
   * Assert: must NOT contain 'bad' AND must contain 'good'.
   * Better violation messages than combining notContain + contain separately.
   */
  useInsteadOf(bad: ExpressionMatcher, good: ExpressionMatcher): this {
    return this.addCondition(classUseInsteadOf(bad, good))
  }

  /**
   * Assert that matched classes do not have empty bodies (zero members).
   */
  notHaveEmptyBody(): this {
    return this.addCondition(classNotHaveEmptyBody())
  }
}
nativeSteps(ClassRuleBuilder)

/**
 * Entry point for class architecture rules.
 *
 * Returns a `ClassRuleBuilder` that operates on all `ClassDeclaration`
 * nodes across the project's source files.
 *
 * @example
 * classes(p).that().extend('BaseService').should().beExported().check()
 */
export function classes(project: ArchProject): ClassRuleBuilder {
  return nativeCalled('classes', '@nielspeter/eess-ts', nativePassed([project]), () => {
    return new ClassRuleBuilder(project)
  })
}
