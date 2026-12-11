/**
 * What eess-ts's GraphQL schema functions hand back (`queries()`, `mutations()`, `typesNamed()`,
 * `returnListOf()`, `haveFields()`, `acceptArgs()`, `haveMatchingResolver()`): a token named by the
 * call that made it, which the engine reads in a schema rule's plan. Asked by its caller of the
 * schema elements it holds (`predicate.test(element)`, `condition.evaluate(elements, context)`), it
 * is judged by the engine (`graphql/asked.rs`, finding 5960), as eess-ts's other tokens are
 * (`core/recorded.ts`): each element is sent as the members the tokens read of it as they are, and
 * what a token reads by calling `graphql`'s objects is read here when the engine asks for it, as
 * the token read it, so what that throws is thrown.
 */
import type { ArchViolation, Condition, ConditionContext, Predicate } from '@nielspeter/eess'
import {
  isRecord,
  nativeChainToPlan,
  nativeDecline,
  nativeRecipes,
} from '@nielspeter/eess/internal'
import type { NativePlanContext } from '@nielspeter/eess/internal'
import { describedAs, recordedAs } from '../core/recorded.js'
import { nativeAskTs } from '../native-collect.js'
import type { SchemaElement } from './schema-predicates.js'

const DIALECT = 'eess-ts'
const FROM = '@nielspeter/eess-ts/graphql'

/** A member as the engine reads it: a text, `null` for `undefined` or `null`, else what it is. */
function textOf(v: unknown): unknown {
  if (typeof v === 'string') return v
  if (v === undefined || v === null) return null
  return { notText: typeof v }
}

/**
 * A `SchemaElement` as the engine reads it: `typeName`, `fieldName`, `filePath`, and whether `field`
 * is `undefined`, another falsy value or present (`queries()` reads `field !== undefined`,
 * `acceptArgs()` `!field`).
 */
function elementOf(element: unknown): Record<string, unknown> {
  if (typeof element !== 'object' || element === null) return { notSchema: typeof element }
  const field: unknown = Reflect.get(element, 'field')
  return {
    schema: {
      typeName: textOf(Reflect.get(element, 'typeName')),
      fieldName: textOf(Reflect.get(element, 'fieldName')),
      filePath: textOf(Reflect.get(element, 'filePath')),
      field: field === undefined ? 'absent' : field ? 'present' : 'falsy',
    },
  }
}

/** A name as the engine compares it: a text, else `null`, which equals none. */
function nameOf(v: unknown): string | null {
  return typeof v === 'string' ? v : null
}

/**
 * `{"call": "schemaReads", "read", "elements": [index…]}` of the elements the caller gave: what the
 * token reads by calling `graphql`'s objects, read as it reads it: `fields`
 * (`Object.keys(objectType.getFields())`), `args` (`field.args.map((a) => a.name)`), `type`
 * (`field.type.toString()`), `name` (`field.name`).
 */
function schemaReadsOf(
  call: Record<string, unknown>,
  given: readonly SchemaElement[],
): Record<string, unknown> {
  if (call['call'] !== 'schemaReads')
    return { declined: `the engine asked a ${String(call['call'])} of a schema element` }
  const read = call['read']
  const indices: unknown = call['elements']
  const results: unknown[] = []
  for (const i of Array.isArray(indices) ? indices : []) {
    const element = typeof i === 'number' ? given[i] : undefined
    if (element === undefined) return { declined: 'a read of an element the caller did not give' }
    if (read === 'fields') {
      results.push(Object.keys(element.objectType.getFields()))
      continue
    }
    const field = element.field
    if (!field) return { declined: `a ${String(read)} read of an element with no field` }
    if (read === 'args') results.push(field.args.map((a) => a.name).map(nameOf))
    else if (read === 'type') results.push(String(field.type.toString()))
    else if (read === 'name') results.push(nameOf(field.name))
    else return { declined: `a schema read \`${String(read)}\`` }
  }
  return { results }
}

/** One call the caller made of `token`, judged by the engine on the elements it gave. */
function asked(
  name: string,
  token: object,
  method: 'test' | 'evaluate',
  given: readonly SchemaElement[],
  context?: ConditionContext,
): Record<string, unknown> {
  const recipe = nativeRecipes.get(token)
  if (recipe === undefined)
    return nativeDecline(
      DIALECT,
      `${name}()`,
      'rule-kind-not-ported',
      `${name}() made where the recorder does not reach, so the engine has no recipe for it`,
    )
  const ctx: NativePlanContext = { opaque: [], unrecorded: [] }
  const plan = { chain: nativeChainToPlan(recipe, ctx) }
  if (ctx.opaque.length > 0)
    return nativeDecline(
      DIALECT,
      `${name}()`,
      'value-not-data',
      ctx.opaque[0] ?? 'a value that is not data',
    )
  const request = {
    op: 'elements',
    method,
    plan,
    elements: given.map(elementOf),
    ...(context === undefined ? {} : { context }),
    tsconfig: [],
  }
  return nativeAskTs(`${name}()`, request, (call) => schemaReadsOf(call, given))
}

/** A finding the engine wrote, in the condition's own order of members. */
function isViolation(v: unknown): v is ArchViolation {
  return isRecord(v) && typeof v['element'] === 'string' && typeof v['message'] === 'string'
}

/** A schema predicate the engine judges: `name` is the function that made it. */
export function schemaPredicate(name: string, args: ArrayLike<unknown>): Predicate<SchemaElement> {
  const token: Predicate<SchemaElement> = {
    get description(): string {
      return describedAs(name, token, 'test').description
    },
    test: (element: SchemaElement): boolean =>
      asked(name, token, 'test', [element])['value'] === true,
  }
  return recordedAs(token, name, FROM, args)
}

/** A schema condition the engine judges: `name` is the function that made it. */
export function schemaCondition(name: string, args: ArrayLike<unknown>): Condition<SchemaElement> {
  const token: Condition<SchemaElement> = {
    get description(): string {
      return describedAs(name, token, 'evaluate').description
    },
    evaluate: (elements: SchemaElement[], context: ConditionContext): ArchViolation[] => {
      const said = asked(name, token, 'evaluate', elements, context)
      return Array.isArray(said['violations']) ? said['violations'].filter(isViolation) : []
    },
  }
  return recordedAs(token, name, FROM, args)
}
