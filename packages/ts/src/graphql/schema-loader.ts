import { ArchConfigError } from '@nielspeter/eess'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { createRequire } from 'node:module'
import { nativeTsCall } from '../native-call.js'
import { list, rec, str } from '../native-read.js'

/**
 * A parsed GraphQL schema with per-file document tracking.
 *
 * The schema is the merged result of all matched .graphql files.
 * Documents preserve per-file source information for violation reporting.
 */
export interface LoadedSchema {
  /** The merged GraphQL schema object (from `graphql` package's buildSchema) */
  readonly schema: GraphQLSchemaLike
  /** Per-file parsed documents with source location info */
  readonly documents: ReadonlyArray<{
    readonly filePath: string
    readonly sdl: string
  }>
}

/**
 * Minimal interface for the parts of GraphQLSchema we use.
 * Avoids importing graphql types at the module level (optional peer dep).
 */
export interface GraphQLSchemaLike {
  getQueryType(): GraphQLObjectTypeLike | undefined | null
  getMutationType(): GraphQLObjectTypeLike | undefined | null
  getTypeMap(): Record<string, GraphQLTypeLike>
}

/**
 * Minimal interface for GraphQL object types.
 */
export interface GraphQLObjectTypeLike {
  readonly name: string
  getFields(): Record<string, GraphQLFieldLike>
}

/**
 * Minimal interface for GraphQL fields.
 */
export interface GraphQLFieldLike {
  readonly name: string
  readonly type: GraphQLTypeLike
  readonly args: ReadonlyArray<GraphQLArgumentLike>
}

/**
 * Minimal interface for GraphQL arguments.
 */
export interface GraphQLArgumentLike {
  readonly name: string
  readonly type: GraphQLTypeLike
}

/**
 * Minimal interface for GraphQL types.
 */
export interface GraphQLTypeLike {
  readonly toString: () => string
}

/**
 * GraphQL package interface — the subset of functions we use.
 */
interface GraphQLPackage {
  buildSchema: (sdl: string) => GraphQLSchemaLike
}

// Cached reference to the graphql package. Module-level state, swappable via
// setGraphQLLoaderForTests() below — safe only because Vitest gives each test
// FILE its own instance of this module (vitest.config.ts pins `isolate: true`
// and says why: bug 0080). A worker that reused this module across files
// would let one file's swapped loader leak into another's.
let cachedGraphQL: GraphQLPackage | undefined

/**
 * The actual loading step, indirected through a swappable reference (see
 * {@link setGraphQLLoaderForTests}). Uses createRequire for synchronous
 * loading since schema loading is synchronous.
 */
function defaultLoadGraphQL(): GraphQLPackage {
  const esmRequire = createRequire(import.meta.url)
  // `createRequire` returns `any` for an optional peer dependency resolved at
  // runtime, so there is no typed path here — the JS-interop boundary ADR-005
  // allows. The `catch` below is the real guard: a missing or malformed
  // `graphql` throws with an install instruction rather than failing later on a
  // property access (bug 0049).
  // One id: `adr005/no-as-cast-module`, which this directive also named, was
  // declared only by a test of eess-ts's own suite that the native cutover
  // retired, and no gate runs it (bug 0177's check names a waiver that
  // suppresses nothing).
  // eess-exclude eess/adr005-no-type-assertions: optional peer dep, no typed path
  return esmRequire('graphql') as GraphQLPackage
}

let loadGraphQL: () => GraphQLPackage = defaultLoadGraphQL

/**
 * Load the graphql package synchronously. Throws a clear error describing why
 * the package could not be used.
 */
function requireGraphQL(): GraphQLPackage {
  if (cachedGraphQL) return cachedGraphQL

  try {
    cachedGraphQL = loadGraphQL()
    return cachedGraphQL
  } catch (cause) {
    // The install instruction only answers "the `graphql` package itself is
    // missing". Node's own MODULE_NOT_FOUND names the specifier it failed to
    // resolve: requiring the missing top-level package throws
    // "Cannot find module 'graphql'", while requiring an installed-but-corrupt
    // package (one of ITS internal files missing) throws naming that internal
    // file instead — same code, different specifier. Checking the message for
    // the exact top-level specifier (verified against Node's actual output,
    // see the fixture in tests/graphql/schema-loader-require-errors.test.ts)
    // is what keeps a corrupt install from being told to run an install that
    // cannot fix it. Every other cause — that corrupt-internal-file case, a
    // version mismatch, a throw from `graphql`'s own module initialisation —
    // used to be reported as "not installed" too, discarding the one line
    // that would have told the reader what actually happened. Found by
    // running `preset/recommended/no-silent-catch` over our own `src/` for
    // the first time.
    const notInstalled =
      cause instanceof Error &&
      'code' in cause &&
      cause.code === 'MODULE_NOT_FOUND' &&
      /Cannot find module 'graphql'/.test(cause.message)
    if (notInstalled) {
      throw new ArchConfigError(
        'requireGraphQL',
        '[eess-ts/graphql] The "graphql" package is required but not installed.\n' +
          'Install it with: npm install graphql',
        { cause },
      )
    }
    throw new ArchConfigError(
      'requireGraphQL',
      `[eess-ts/graphql] The "graphql" package is installed but could not be loaded: ${
        cause instanceof Error ? cause.message : String(cause)
      }`,
      { cause },
    )
  }
}

/**
 * Load and parse .graphql files matching a glob pattern relative to a root directory.
 *
 * @param rootDir - The root directory to resolve the glob against
 * @param glob - Glob pattern for .graphql files (e.g. 'schema/*.graphql')
 * @returns A LoadedSchema with the merged schema and per-file documents
 * @throws If no .graphql files are found or if SDL is invalid
 */
export function loadSchemaFromGlob(rootDir: string, glob: string): LoadedSchema {
  return nativeCalled(
    'loadSchemaFromGlob',
    '@nielspeter/eess-ts/graphql',
    nativePassed([rootDir, glob]),
    () => {
      const { sdl, documents } = graphqlFiles(rootDir, glob)
      return buildLoadedSchema(sdl, documents)
    },
  )
}

/**
 * The `.graphql` files under `rootDir` whose path from it `glob` matches, read, in order, and their
 * texts joined by a line break: the engine's walk and match (finding 5320). None is eess-ts's
 * `ArchConfigError`, as the engine answers it.
 */
export function graphqlFiles(
  rootDir: string,
  glob: string,
): { sdl: string; documents: Array<{ filePath: string; sdl: string }> } {
  const found = rec(nativeTsCall('loadSchemaFromGlob', [rootDir, glob]))
  const refused = rec(found['configError'])
  const subject = str(refused['subject'])
  const message = str(refused['message'])
  if (subject !== undefined && message !== undefined) throw new ArchConfigError(subject, message)
  const documents = list(found['documents']).map((d) => ({
    filePath: str(rec(d)['filePath']) ?? '',
    sdl: str(rec(d)['sdl']) ?? '',
  }))
  return { sdl: documents.map((d) => d.sdl).join('\n'), documents }
}

/**
 * Load a schema from a raw SDL string.
 *
 * @param sdl - GraphQL Schema Definition Language string
 * @param sourcePath - Optional file path for error reporting
 * @returns A LoadedSchema
 */
export function loadSchemaFromSDL(sdl: string, sourcePath?: string): LoadedSchema {
  return nativeCalled(
    'loadSchemaFromSDL',
    '@nielspeter/eess-ts/graphql',
    nativePassed([sdl, sourcePath]),
    () => {
      const documents = [{ filePath: sourcePath ?? '<inline>', sdl }]
      return buildLoadedSchema(sdl, documents)
    },
  )
}

/**
 * Build a LoadedSchema from concatenated SDL and per-file document list.
 */
function buildLoadedSchema(
  sdl: string,
  documents: Array<{ filePath: string; sdl: string }>,
): LoadedSchema {
  const gql = requireGraphQL()
  const schema = gql.buildSchema(sdl)
  return { schema, documents }
}

/**
 * The schema a schema rule is judged from (`schema()`, `schemaFromSDL()`): the engine reads its SDL
 * (finding 5320). `graphql` is required first, as eess-ts requires it for every schema: with it
 * not installed, the rule refuses with eess-ts's own error (finding 5631). Its `buildSchema` is
 * called only to build the schema object where something asks for it, and where the engine does
 * not read the SDL, to throw what it throws of it, as eess-ts did.
 */
export function ruleSchema(
  sdl: string,
  documents: Array<{ filePath: string; sdl: string }>,
): LoadedSchema {
  const gql = requireGraphQL()
  if (nativeTsCall('readsSchema', [sdl]) !== true)
    return { schema: gql.buildSchema(sdl), documents }
  let built: GraphQLSchemaLike | undefined
  return {
    get schema(): GraphQLSchemaLike {
      built ??= gql.buildSchema(sdl)
      return built
    },
    documents,
  }
}

/**
 * Check whether the graphql package is available.
 * Used by the runtime guard in the barrel export.
 */
export function isGraphQLAvailable(): boolean {
  return nativeCalled('isGraphQLAvailable', '@nielspeter/eess-ts/graphql', [], () => {
    try {
      requireGraphQL()
      return true
    } catch (err) {
      // `false` is the honest answer for BOTH "not installed" and "installed but
      // broken". This is an availability PROBE — making it rethrow turned the
      // barrel export's runtime guard into a crash. The distinction between the
      // two causes is preserved and reported by `loadSchemaFromSDL`'s throw,
      // which `schema-loader-require-errors.test.ts` pins.
      void err
      return false
    }
  })
}

/**
 * Replace how `graphql` is loaded. **Tests only** —
 * [ts-archunit bug 0080](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0080-a-node-module-mock-does-not-isolate-under-full-suite-concurrency.md):
 * `vi.doMock('node:module', ...)` intercepts a Node builtin, which is not
 * reliably isolated per-file under Vitest's worker-reuse defaults and failed
 * intermittently under full-suite load. This seam replaces only this
 * module's own loading step — nothing shared with any other file to race on.
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function setGraphQLLoaderForTests(loader: () => GraphQLPackage): void {
  loadGraphQL = loader
}
