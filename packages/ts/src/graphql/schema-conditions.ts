import type { Condition } from '@nielspeter/eess'
import { nativePassed } from '@nielspeter/eess/internal'
import { schemaCondition } from './schema-asked.js'
import type { SchemaElement } from './schema-predicates.js'

/**
 * Assert that a type has all listed fields.
 *
 * When applied to a type-level SchemaElement, checks that the object type
 * defines all the named fields. When applied to a field-level element,
 * checks the parent type.
 *
 * @param names - Field names that must exist on the type
 */
export function haveFields(...names: string[]): Condition<SchemaElement> {
  return schemaCondition('haveFields', names)
}

/**
 * Assert that a field accepts all listed arguments.
 *
 * Only applies to field-level SchemaElements. Type-level elements are skipped.
 *
 * @param names - Argument names that must exist on the field
 */
export function acceptArgs(...names: string[]): Condition<SchemaElement> {
  return schemaCondition('acceptArgs', names)
}

/**
 * Assert that each schema field has a matching resolver export.
 *
 * Cross-references schema fields with TypeScript resolver files.
 * A field "users" on type "Query" is matched if any resolver file exports
 * a function/variable named "users" or contains a property assignment "Query.users".
 *
 * @param resolverFileTexts - Map of file paths to their source text (for matching)
 */
export function haveMatchingResolver(
  resolverFileTexts: ReadonlyMap<string, string>,
): Condition<SchemaElement> {
  return schemaCondition('haveMatchingResolver', nativePassed([resolverFileTexts]))
}
