import { recordedPredicate } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Predicate } from '@nielspeter/eess'

/**
 * Matches classes that extend the named class, directly or through intermediate classes (bug
 * 0295, ADR-017) — at each level written as its name, or through an aliased import, a namespace
 * member or a mixin call. `class Foo extends Bar` and `class Baz extends Foo` both match
 * `extend('Bar')`.
 */
export function extend(_className: string): Predicate<ClassDeclaration> {
  return recordedPredicate('extend', '@nielspeter/eess-ts', nativePassed([_className]))
}

/**
 * Matches classes that implement the interface: in their own `implements` clause, an ancestor
 * class's, or through an interface that extends it (bug 0295, ADR-017) — at each level as
 * written, or through an aliased import.
 */
export function implement(_interfaceName: string): Predicate<ClassDeclaration> {
  return recordedPredicate('implement', '@nielspeter/eess-ts', nativePassed([_interfaceName]))
}

/**
 * Matches classes that have a decorator with the given name — as written, or imported under
 * an alias.
 *
 * @example haveDecorator('Controller') matches `@Controller class Foo {}`
 */
export function haveDecorator(_name: string): Predicate<ClassDeclaration> {
  return recordedPredicate('haveDecorator', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Matches classes that have a decorator whose name — as written, or the name an aliased
 * import stands for — matches the regex.
 */
export function haveDecoratorMatching(_regex: RegExp): Predicate<ClassDeclaration> {
  return recordedPredicate('haveDecoratorMatching', '@nielspeter/eess-ts', nativePassed([_regex]))
}

/**
 * Matches abstract classes.
 */
export function areAbstract(): Predicate<ClassDeclaration> {
  return recordedPredicate('areAbstract', '@nielspeter/eess-ts', [])
}

/**
 * Matches classes that have a method with the given name.
 */
export function haveMethodNamed(_name: string): Predicate<ClassDeclaration> {
  return recordedPredicate('classHaveMethodNamed', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Matches classes that have a method whose name matches the regex.
 */
export function haveMethodMatching(_regex: RegExp): Predicate<ClassDeclaration> {
  return recordedPredicate('haveMethodMatching', '@nielspeter/eess-ts', nativePassed([_regex]))
}

/**
 * Matches classes that have a property with the given name.
 */
export function havePropertyNamed(_name: string): Predicate<ClassDeclaration> {
  return recordedPredicate('havePropertyNamed', '@nielspeter/eess-ts', nativePassed([_name]))
}
