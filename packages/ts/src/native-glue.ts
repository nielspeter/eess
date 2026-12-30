/**
 * eess-ts's native host glue, loaded before anything else by each of the package's entry points
 * (the entries `scripts/seam-entries.mjs` generates) and by the suite's `setupFiles` (finding
 * 4749). It sits at the `src` root, outside every boundary of the package, and reaches eess-ts's
 * own modules from outside: `core` asks it through `core/native-hooks.ts` (filled here), and the
 * builders, presets and models stay eess-ts's as written; what they did for the native host is
 * done here, on their classes, and through the kernel's recorder.
 */
import {
  nativeRegisterPresetRules,
  nativeRegisterEntryMade,
  nativeRecipes,
  nativeStep,
} from '@nielspeter/eess/internal'
import { registerNativeGlue, type NativeGlue } from './core/native-hooks.js'
import { RuleBuilder } from './core/rule-builder.js'
import { TerminalBuilder } from './core/terminal-builder.js'
import { CallRuleBuilder } from './builders/call-rule-builder.js'
import { ClassRuleBuilder } from './builders/class-rule-builder.js'
import { CrossProjectBuilder } from './builders/correspondence-builder.js'
import * as crossLayer from './builders/cross-layer-builder.js'
import { FunctionRuleBuilder } from './builders/function-rule-builder.js'
import { JsxRuleBuilder } from './builders/jsx-rule-builder.js'
import { ModuleRuleBuilder } from './builders/module-rule-builder.js'
import { ScopedFunctionRuleBuilder } from './builders/scoped-function-rule-builder.js'
import { SliceRuleBuilder } from './builders/slice-rule-builder.js'
import { TypeRuleBuilder } from './builders/type-rule-builder.js'
import { GraphqlRuleBuilder } from './graphql/graphql-rule-builder.js'
import { ResolverRuleBuilder } from './graphql/resolver-rule-builder.js'
import { DuplicateBodiesBuilder } from './smells/duplicate-bodies.js'
import { InconsistentSiblingsBuilder } from './smells/inconsistent-siblings.js'
import { TsconfigBuilder } from './tsconfig/tsconfig-builder.js'
import { SmellBuilder } from './smells/smell-builder.js'
import {
  nativeCollected,
  nativeTerminalNext,
  nativeTsReceipt,
  nativeTsReplayed,
  nativeTsHead,
  nativeTsStep,
  nativeTsBase,
  nativeSubjects,
  nativeSelect,
  nativeTsExaminedRoute,
  nativeTsFactsRoute,
  nativeTsOutsideRoute,
  nativeTsInertAdviceRoute,
  nativeTsZeroSubjectsRoute,
  nativePresetRules,
  nativeResolverFiles,
  nativeProjectFiles,
} from './native-collect.js'
import { compilerOptionsAnswered } from './native-checker.js'
import { projectViewTsconfigs } from './native-view.js'
import type { SourceFile } from 'ts-morph'
import {
  nativeDiagnose,
  nativeDiagnosis,
  nativeOrphanExclusions,
  nativeUniversePaths,
} from './native-diagnose.js'
import { member } from './native-read.js'
import { NativeHostError } from '@nielspeter/eess/internal'
import { isRecord } from '@nielspeter/eess/internal'
import './native-stranger.js'

declare module './core/native-hooks.js' {
  /** What `core` asks the glue (finding 4749). */
  interface NativeGlue {
    /** `collectWithAssertionGuard()`: the engine's receipt (`terminal-builder.ts`). */
    collected: typeof nativeCollected
    /** The terminal about to collect (`check()`, `warn()`, `violations()`). */
    terminalNext: typeof nativeTerminalNext
    /** `violations()`'s receipt, as the engine's terminal answered it. */
    receipt: typeof nativeTsReceipt
    /** What `executeCheck`/`executeWarn` replay of the engine's terminal (`execute-rule.ts`). */
    replayed: typeof nativeTsReplayed
    /** `diagnose(rules, project?)`, the engine's (`diagnose.ts`). */
    diagnose: typeof nativeDiagnose
    diagnosis: typeof nativeDiagnosis
    /** `orphanExclusions(rules, options?)`, the engine's (`orphan-exclusions.ts`). */
    orphanExclusions: typeof nativeOrphanExclusions
    /** A project's file paths as the engine reads them (`path-universe.ts`). */
    universePaths: typeof nativeUniversePaths
    /** `project()`'s and `workspace()`'s `getSourceFiles()`: each file's view (`project.ts`, finding 4345). */
    projectFiles: typeof projectFiles
    /** `project()`'s and `workspace()`'s `getCompilerOptions()`, as TypeScript reads the tsconfig (finding 4345). */
    compilerOptions: typeof compilerOptionsAnswered
    /** The tsconfigs a view's project stands for (`loadedTsconfigsOf`, `workspaceTsconfigsOf`). */
    viewTsconfigs: typeof projectViewTsconfigs
  }
}

/**
 * The views of a project's files as ts-morph's `SourceFile`s, which they stand in for (decision
 * 4340), and ts-morph's own for a file the engine sends no view of: the same objects, written as
 * an overload rather than an `as` (ADR-005).
 */
function projectFiles(project: { tsconfig: string } | { tsconfigs: string[] }): SourceFile[]
function projectFiles(project: { tsconfig: string } | { tsconfigs: string[] }): unknown[] {
  return nativeProjectFiles(project)
}

// ─── What eess-ts's own builders answer natively (findings 4378, 4641, 4675) ───────────────

// `subjects()` and `select()` of every eess-ts builder: each element eess-ts's own over the engine's
// view. Not configurable, so the seam neither wraps nor counts them; the methods answer only in the
// survey (EESS_NATIVE_SURVEY). Defined before the heads below, whose recorder wraps the rest.
Object.defineProperty(RuleBuilder.prototype, 'subjects', {
  value: function subjects(this: RuleBuilder<unknown>): readonly unknown[] {
    return nativeSubjects(this)
  },
  configurable: false,
  writable: false,
  enumerable: false,
})
Object.defineProperty(RuleBuilder.prototype, 'select', {
  value: function select(
    this: RuleBuilder<unknown>,
    opts: Parameters<RuleBuilder<unknown>['select']>[0],
  ): ReturnType<RuleBuilder<unknown>['select']> {
    return nativeSelect(this, opts)
  },
  configurable: false,
  writable: false,
  enumerable: false,
})

// `examinedUnits()`, `inertAdvice()` and `zeroSubjectsAdvice()`: the engine's.
// `MappedCrossLayerBuilder` and `PairFinalBuilder` are read off the module by name, not imported:
// nothing of eess-ts names them, as their declarations say (each excluded from
// `eess/no-unused-exports`), and the glue does not change that.
const classOf = (name: string): { prototype: object } => {
  const cls: unknown = Reflect.get(crossLayer, name)
  if (typeof cls !== 'function' || !isRecord(cls.prototype))
    throw new NativeHostError(`eess-ts's cross-layer module has no class ${name}`)
  return { prototype: cls.prototype }
}
const mapped: unknown = Reflect.get(crossLayer, 'MappedCrossLayerBuilder')
for (const cls of [
  RuleBuilder,
  CrossProjectBuilder,
  SliceRuleBuilder,
  GraphqlRuleBuilder,
  DuplicateBodiesBuilder,
  InconsistentSiblingsBuilder,
  TsconfigBuilder,
  classOf('PairFinalBuilder'),
]) {
  nativeTsExaminedRoute(cls)
}
nativeTsInertAdviceRoute(InconsistentSiblingsBuilder)
// What a builder says of itself, read off its plan by the engine (finding 5203): on each class that
// declares one of the methods, the base declarations (`TerminalBuilder`'s own base, `RuleBuilder`)
// first, which answer a builder with no plan from its declaration (finding 5956's step 8).
nativeTsFactsRoute(
  { prototype: Reflect.getPrototypeOf(TerminalBuilder.prototype) ?? {} },
  'TerminalBuilder',
)
nativeTsFactsRoute(RuleBuilder, 'RuleBuilder')
// `RuleBuilder`'s pipeline as a class written outside eess-ts reaches it (`super.collectViolations()`).
nativeTsOutsideRoute(RuleBuilder)
for (const cls of [
  CallRuleBuilder,
  ClassRuleBuilder,
  FunctionRuleBuilder,
  JsxRuleBuilder,
  ModuleRuleBuilder,
  ScopedFunctionRuleBuilder,
  TypeRuleBuilder,
  CrossProjectBuilder,
  SliceRuleBuilder,
  GraphqlRuleBuilder,
  ResolverRuleBuilder,
  SmellBuilder,
  DuplicateBodiesBuilder,
  InconsistentSiblingsBuilder,
  TsconfigBuilder,
  crossLayer.CrossLayerBuilder,
  classOf('PairFinalBuilder'),
]) {
  nativeTsFactsRoute(cls)
}
nativeTsZeroSubjectsRoute(TerminalBuilder)

// A builder class written outside eess-ts extends these (finding 4633, structural).
nativeTsBase(RuleBuilder)
nativeTsBase(TerminalBuilder)

// `crossLayer(p)….mapping(fn)`: the engine resolves the layers and asks `fn` of each pair of their
// files when the rule is judged (the caller's function, called back), as eess-ts's `mapping()` does
// now; nothing is read here. Each layer keeps its name and glob, which `globs()` reads. Fewer than
// two layers is eess-ts's own refusal, from its own method.
const { CrossLayerBuilder } = crossLayer
const ownMapping: unknown = Reflect.get(CrossLayerBuilder.prototype, 'mapping')
const mappingStep: PropertyDescriptor = {
  value: function mapping(
    this: crossLayer.CrossLayerBuilder,
    fn: Parameters<crossLayer.CrossLayerBuilder['mapping']>[0],
  ): unknown {
    // The layers as the builder's recorded steps name them (ADR-025 clause 2): `layer(name, glob)`.
    const defs = (nativeRecipes.get(this) ?? []).filter((step) => step.name === 'layer')
    if (defs.length < 2)
      return typeof ownMapping === 'function' ? Reflect.apply(ownMapping, this, [fn]) : undefined
    const layers = defs.map((step) => ({
      name: String(step.args[0]),
      pattern: String(step.args[1]),
      files: [],
    }))
    if (typeof mapped !== 'function')
      throw new NativeHostError("eess-ts's cross-layer module has no class MappedCrossLayerBuilder")
    return Reflect.construct(mapped, [layers, [], member(this, 'project')])
  },
  configurable: true,
  writable: true,
  enumerable: false,
}
nativeStep(CrossLayerBuilder.prototype, 'mapping', mappingStep)
Object.defineProperty(CrossLayerBuilder.prototype, 'mapping', mappingStep) // a step, as the method it replaces (finding 4281)

// ─── The head of each builder's plan, read from its fields (ADR-025 clause 2) ─────────────

const projectField = (b: object): unknown => member(b, 'project')
nativeTsHead(CallRuleBuilder, (b) => [nativeTsStep('calls', [projectField(b)])])
nativeTsHead(ClassRuleBuilder, (b) => [nativeTsStep('classes', [projectField(b)])])
nativeTsHead(FunctionRuleBuilder, (b) => [
  nativeTsStep('functions', [projectField(b), member(b, '_collectionOptions')]),
])
nativeTsHead(JsxRuleBuilder, (b) => [nativeTsStep('jsxElements', [projectField(b)])])
nativeTsHead(ModuleRuleBuilder, (b) => [nativeTsStep('modules', [projectField(b)])])
nativeTsHead(TypeRuleBuilder, (b) => [nativeTsStep('types', [projectField(b)])])
nativeTsHead(ScopedFunctionRuleBuilder, (b) => [
  nativeTsStep('within', [member(b, 'callSelection')]),
  nativeTsStep('functions', [], undefined),
])
nativeTsHead(SliceRuleBuilder, (b) => [nativeTsStep('slices', [projectField(b)])])
nativeTsHead(CrossLayerBuilder, (b) => [nativeTsStep('crossLayer', [projectField(b)])])
nativeTsHead(TsconfigBuilder, (b) => [nativeTsStep('tsconfig', [projectField(b)])])
nativeTsHead(DuplicateBodiesBuilder, (b) => [
  nativeTsStep('smells', []),
  nativeTsStep('duplicateBodies', [projectField(b)], undefined),
])
nativeTsHead(InconsistentSiblingsBuilder, (b) => [
  nativeTsStep('smells', []),
  nativeTsStep('inconsistentSiblings', [projectField(b)], undefined),
])
// `crossProject(p)` keeps no project (its sides carry theirs, and eess-ts reads none of its own), so
// one made with `new` is read at its first `side(name, source, keyFn)`: `crossProject` of the
// project the source's own head names, which the engine holds every side to (finding 4830).
// Anything else has no head, and is declined by that where it is judged, never guessed.
nativeTsHead(CrossProjectBuilder, (_builder, call) => {
  const source = call?.name === 'side' ? call.args[1] : undefined
  const head =
    typeof source === 'object' && source !== null ? nativeRecipes.get(source)?.[0] : undefined
  return head === undefined || head.args.length === 0
    ? undefined
    : [nativeTsStep('crossProject', [head.args[0]])]
})

// ─── Presets and entries the engine answers through the kernel's recorder ─────────────────

for (const preset of [
  'recommended',
  'strictBoundaries',
  'layeredArchitecture',
  'dataLayerIsolation',
  'agentGuardrails',
]) {
  nativeRegisterPresetRules('@nielspeter/eess-ts/presets', preset, nativePresetRules(preset))
}

// `resolvers(p, glob)` filters its files as it is called; the engine selects a resolver rule's
// files itself, so the filter (eess-ts's own `resolvers`) runs only where eess-ts's JavaScript
// reads them, counted as JavaScript work (finding 4675).
nativeRegisterEntryMade('@nielspeter/eess-ts/graphql', 'resolvers', (args, own) => {
  const files = nativeResolverFiles(() => {
    const files: unknown = member(own(), 'sourceFiles')
    const listed: unknown[] = Array.isArray(files) ? files : []
    return listed
  })
  return Reflect.construct(ResolverRuleBuilder, [files, args[1], args[0]])
})

// `schema(p, glob)`: eess-ts's own function runs (the engine walks and reads the `.graphql` files,
// and a fault is thrown as eess-ts threw it), and the rule is the engine's schema rule over their
// texts joined, named by the first file, as eess-ts's `SchemaRuleBuilder` reads its loaded schema:
// `schemaFromSDL(sdl, firstFile)` (finding 5320).
nativeRegisterEntryMade('@nielspeter/eess-ts/graphql', 'schema', (_args, own) => {
  const built = own()
  const documents: unknown = member(member(built, 'loaded'), 'documents')
  if (typeof built !== 'object' || built === null || !Array.isArray(documents))
    throw new NativeHostError("eess-ts's schema() made no schema rule over loaded documents")
  const sdl = documents.map((d: unknown) => String(member(d, 'sdl'))).join('\n')
  const first: unknown = member(documents[0], 'filePath')
  nativeRecipes.set(built, [
    {
      name: 'schemaFromSDL',
      from: '@nielspeter/eess-ts/graphql',
      args: [sdl, typeof first === 'string' ? first : undefined],
    },
  ])
  return built
})

const glue: NativeGlue = {
  loaded: true,
  collected: nativeCollected,
  terminalNext: nativeTerminalNext,
  receipt: nativeTsReceipt,
  replayed: nativeTsReplayed,
  diagnose: nativeDiagnose,
  diagnosis: nativeDiagnosis,
  orphanExclusions: nativeOrphanExclusions,
  universePaths: nativeUniversePaths,
  projectFiles,
  compilerOptions: compilerOptionsAnswered,
  viewTsconfigs: projectViewTsconfigs,
}
registerNativeGlue(glue)
