import { describe, it, expect } from 'vitest'
import * as rootExports from '../../src/index.js'
import * as graphqlExports from '../../src/graphql/index.js'
import { RuleBuilder } from '../../src/core/rule-builder.js'
import { TerminalBuilder } from '../../src/core/terminal-builder.js'
import { and, or } from '../../src/core/combinators.js'
import { resideInFolder } from '../../src/predicates/identity.js'
import type { Located } from '../../src/predicates/identity.js'
import type { Predicate } from '@nielspeter/eess'

/** Stands in for any predicate that matches on something other than a path. */
const globless: Predicate<Located> = {
  description: 'declares no globs',
  test: () => true,
}

/**
 * Every builder class reachable from the two public entry points, classified.
 *
 * A builder that takes a glob and does not declare it is invisible to
 * `doctor`, which is the whole mechanism silently not working for that
 * builder. A builder that takes no glob is legitimately silent. The
 * difference cannot be derived, so it is written down — and the test below
 * fails when a new builder appears in neither list, which is what stops the
 * next builder from being added without anyone deciding.
 */
const DECLARES_GLOBS = [
  'CallRuleBuilder',
  'ClassRuleBuilder',
  'FunctionRuleBuilder',
  'JsxRuleBuilder',
  'ModuleRuleBuilder',
  'TypeRuleBuilder',
  'ScopedFunctionRuleBuilder',
  'SliceRuleBuilder',
  'ResolverRuleBuilder',
  'DuplicateBodiesBuilder',
  'InconsistentSiblingsBuilder',
]

const TAKES_NO_GLOB = [
  // Takes two selections, not paths.
  'CrossProjectBuilder',
  // Asserts compiler options; there is no glob to be wrong about.
  'TsconfigBuilder',
  // `schema()` loads through `loadSchemaFromGlob`, which THROWS on zero
  // matches (src/graphql/schema-loader.ts). That is already the outcome this
  // plan wants, so there is nothing for a diagnosis to add.
  'SchemaRuleBuilder',
  // Abstract; its concrete subclasses are in the list above.
  'SmellBuilder',
  // Abstract, and it holds no glob of its own: whether a GraphQL family takes
  // one is the subclass's business, and its two subclasses land in DIFFERENT
  // lists — `ResolverRuleBuilder` declares the discovery glob above,
  // `SchemaRuleBuilder` takes none for the reason recorded here.
  'GraphqlRuleBuilder',
  // The intermediate step of the crossLayer chain. It is the only one of the
  // two exported: PairFinalBuilder, which holds the layers and does declare
  // them, is reachable only through the chain, so it is covered
  // behaviourally below rather than by reflection.
  'CrossLayerBuilder',
]

describe('globs() reaches every builder', () => {
  const discovered = [...Object.entries(rootExports), ...Object.entries(graphqlExports)]
    .filter(
      ([, value]) =>
        typeof value === 'function' &&
        value !== TerminalBuilder &&
        (Object.prototype.isPrototypeOf.call(TerminalBuilder, value) ||
          value === RuleBuilder ||
          Object.prototype.isPrototypeOf.call(RuleBuilder, value)),
    )
    .map(([name]) => name)

  it('actually discovers the builders', () => {
    // Guard the guard. `[].filter(...)` is `[]`, so short-circuiting the
    // reflection to nothing left "every exported builder is classified"
    // green — the guard's own question, answered "pass".
    expect(discovered).toContain('ModuleRuleBuilder')
    expect(discovered).toContain('ResolverRuleBuilder')
    expect(discovered.length).toBeGreaterThanOrEqual(13)
  })

  it('every exported builder is classified', () => {
    // `src/index.ts` does not export SchemaRuleBuilder or ResolverRuleBuilder
    // — they live behind the `./graphql` subpath — so reflecting over the main
    // entry point alone would be green while ResolverRuleBuilder, the one
    // builder R2a modifies, inherited the empty default.
    const classified = new Set([...DECLARES_GLOBS, ...TAKES_NO_GLOB, 'RuleBuilder'])
    const unclassified = discovered.filter((name) => !classified.has(name))
    expect(unclassified).toEqual([])
  })

  it('every builder said to declare globs overrides the empty default', () => {
    const notOverridden = DECLARES_GLOBS.filter((name) => {
      const cls =
        (rootExports as Record<string, unknown>)[name] ??
        (graphqlExports as Record<string, unknown>)[name]
      if (typeof cls !== 'function') return true
      // Walk to the first prototype that defines globs(). If it is the root's,
      // this builder inherited the `return []` default and declares nothing.
      let proto: object | null = cls.prototype as object
      while (proto !== null && !Object.hasOwn(proto, 'globs')) {
        proto = Object.getPrototypeOf(proto) as object | null
      }
      return proto === TerminalBuilder.prototype
    })
    expect(notOverridden).toEqual([])
  })
})

describe('combinator propagation', () => {
  it('and() is all, or() is any', () => {
    const conjunction = and(resideInFolder('**/a/**'), resideInFolder('**/b/**'))
    expect(conjunction.globs?.op).toBe('all')
    const disjunction = or(resideInFolder('**/a/**'), resideInFolder('**/b/**'))
    expect(disjunction.globs?.op).toBe('any')
  })

  it('keeps a globless input as a retained child rather than dropping it', () => {
    // The shape that reds a working rule if the child is dropped:
    // or(deadGlob, byName) is dead only if BOTH are, and `areExported()`
    // declares no globs at all.
    const disjunction = or(resideInFolder<Located>('**/nowhere/**'), globless)
    expect(disjunction.globs?.children).toHaveLength(2)
    expect(disjunction.globs?.children.filter((c) => 'opaque' in c)).toHaveLength(1)
  })
})
