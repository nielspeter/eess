import type { Predicate } from '@nielspeter/eess'
import { nativePassed } from '@nielspeter/eess/internal'
import { schemaPredicate } from './schema-asked.js'
import type { GraphQLFieldLike, GraphQLObjectTypeLike } from './schema-loader.js'

/**
 * A schema element that predicates and conditions operate on.
 *
 * Represents either an object type or a field within a type.
 */
export interface SchemaElement {
  /** The type this element belongs to (or is) */
  readonly typeName: string
  /** The field name (undefined if the element is a type itself) */
  readonly fieldName?: string
  /** The GraphQL object type */
  readonly objectType: GraphQLObjectTypeLike
  /** The GraphQL field (present when element is a field) */
  readonly field?: GraphQLFieldLike
  /** Source file path (for violation reporting) */
  readonly filePath?: string
}

/**
 * Filter to only Query root type fields.
 */
export function queries(): Predicate<SchemaElement> {
  // `element.typeName === 'Query' && element.field !== undefined`, the engine's (finding 5960).
  return schemaPredicate('queries', [])
}

/**
 * Filter to only Mutation root type fields.
 */
export function mutations(): Predicate<SchemaElement> {
  return schemaPredicate('mutations', [])
}

/**
 * Filter to object types whose name matches the given pattern.
 *
 * @param pattern - Regex or exact string to match type names
 */
export function typesNamed(pattern: RegExp | string): Predicate<SchemaElement> {
  return schemaPredicate('typesNamed', nativePassed([pattern]))
}

/**
 * Filter to fields whose return type is a list of the given type.
 *
 * Matches GraphQL return types like `[User]`, `[User!]`, `[User!]!`.
 *
 * @param typeName - The inner type name (exact string or regex)
 */
export function returnListOf(typeName: string | RegExp): Predicate<SchemaElement> {
  return schemaPredicate('returnListOf', nativePassed([typeName]))
}
