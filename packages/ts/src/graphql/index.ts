export * from '../native-glue.js' /**
 * GraphQL extension for eess-ts.
 *
 * Sub-path export: `import { schema, resolvers } from '@nielspeter/eess-ts/graphql'`
 *
 * Requires the `graphql` npm package as an optional peer dependency.
 * Schema loading will throw a clear error if graphql is not installed.
 */

import type { ArchProject } from '../core/project.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { graphqlFiles, ruleSchema } from './schema-loader.js'
import { SchemaRuleBuilder } from './schema-rule-builder.js'
import { ResolverRuleBuilder } from './resolver-rule-builder.js'

// --- Entry points ---

/**
 * Create a schema rule builder scoped to .graphql files matching the glob.
 *
 * @param projectOrRoot - ArchProject (uses tsconfig root) or a directory path
 * @param glob - Glob pattern for .graphql files (e.g. 'schema/*.graphql')
 * @returns A SchemaRuleBuilder for defining schema architecture rules
 *
 * @example
 * ```typescript
 * import { project } from '@nielspeter/eess-ts'
 * import { schema } from '@nielspeter/eess-ts/graphql'
 *
 * const p = project('tsconfig.json')
 * schema(p, 'src/schema/*.graphql')
 *   .typesNamed(/Collection$/)
 *   .should()
 *   .haveFields('total', 'skip', 'limit', 'items')
 *   .check()
 * ```
 */
export function schema(projectOrRoot: ArchProject | string, glob: string): SchemaRuleBuilder {
  return nativeCalled(
    'schema',
    '@nielspeter/eess-ts/graphql',
    nativePassed([projectOrRoot, glob]),
    () => {
      const rootDir =
        typeof projectOrRoot === 'string'
          ? projectOrRoot
          : extractRootDir(projectOrRoot.tsConfigPath)
      const { sdl, documents } = graphqlFiles(rootDir, glob)
      return new SchemaRuleBuilder(ruleSchema(sdl, documents))
    },
  )
}

/**
 * Create a schema rule builder from a raw SDL string.
 *
 * @param sdl - GraphQL Schema Definition Language string
 * @param sourcePath - Optional file path for error reporting
 * @returns A SchemaRuleBuilder
 */
export function schemaFromSDL(sdl: string, sourcePath?: string): SchemaRuleBuilder {
  return nativeCalled(
    'schemaFromSDL',
    '@nielspeter/eess-ts/graphql',
    nativePassed([sdl, sourcePath]),
    () => {
      return new SchemaRuleBuilder(ruleSchema(sdl, [{ filePath: sourcePath ?? '<inline>', sdl }]))
    },
  )
}

/**
 * Create a resolver rule builder scoped to TypeScript files matching the glob.
 *
 * Resolver files are regular TypeScript — analyzed via ts-morph, not the graphql package.
 * Conditions like contain(call('loader.load')) reuse the body analysis engine.
 *
 * @param p - The loaded ArchProject
 * @param glob - Glob pattern for resolver files (e.g. 'src/resolvers/**')
 * @returns A ResolverRuleBuilder
 *
 * @example
 * ```typescript
 * import { project } from '@nielspeter/eess-ts'
 * import { resolvers } from '@nielspeter/eess-ts/graphql'
 * import { call } from '@nielspeter/eess-ts'
 *
 * const p = project('tsconfig.json')
 * resolvers(p, 'src/resolvers/**')
 *   .that()
 *   .resolveFieldReturning(/^[A-Z]/)
 *   .should()
 *   .contain(call('loader.load'))
 *   .because('prevent N+1 queries')
 *   .check()
 * ```
 */
export function resolvers(p: ArchProject, glob: string): ResolverRuleBuilder {
  return nativeCalled('resolvers', '@nielspeter/eess-ts/graphql', nativePassed([p, glob]), () => {
    // Which files the glob matches by their path from the tsconfig's folder: the engine's (finding 5320).
    const all = p.getSourceFiles()
    const kept = nativeTsCall('resolverFiles', [
      all.map((sf) => sf.getFilePath()),
      glob,
      extractRootDir(p.tsConfigPath),
    ])
    const sourceFiles = all.filter((_, i) => Array.isArray(kept) && kept[i] === true)
    return new ResolverRuleBuilder(sourceFiles, glob, p)
  })
}

// --- Re-exports ---

export { GraphqlRuleBuilder } from './graphql-rule-builder.js'
export { SchemaRuleBuilder } from './schema-rule-builder.js'
export { ResolverRuleBuilder } from './resolver-rule-builder.js'
export { resolveFieldReturning } from './resolver-rule-builder.js'

// Schema predicates (standalone)
export { queries, mutations, typesNamed, returnListOf } from './schema-predicates.js'
export type { SchemaElement } from './schema-predicates.js'

// Schema conditions (standalone)
export { haveFields, acceptArgs, haveMatchingResolver } from './schema-conditions.js'

// Schema loader utilities
export { loadSchemaFromGlob, loadSchemaFromSDL, isGraphQLAvailable } from './schema-loader.js'
export type {
  LoadedSchema,
  GraphQLSchemaLike,
  GraphQLObjectTypeLike,
  GraphQLFieldLike,
  GraphQLArgumentLike,
  GraphQLTypeLike,
} from './schema-loader.js'

// --- Internal helpers ---

import path from 'node:path'
import { nativeTsCall } from '../native-call.js'

function extractRootDir(tsConfigPath: string): string {
  return path.dirname(tsConfigPath)
}
