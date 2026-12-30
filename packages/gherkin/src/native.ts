/**
 * eess-gherkin's half of the native seam (ADR-025 clause 4; the native-only prototype). Every
 * feature set is loaded by eess-gherkin-native (`features`, `parse`), every rule of a
 * `scenarios()` builder is judged there (`rule`: the evidenced receipt before the filters, which
 * the kernel's terminal filters and reports natively), and `.select()` is answered there too. The
 * builder records how it was made (its plan, `eess-plan/1`'s chain) when it is made, so a builder
 * made by `scenarios(set)` or by `new ScenarioRuleBuilder(set)` is the same plan. A predicate or
 * condition the adopter wrote is called back across the seam (clause 6). A rule the engine does not
 * judge fails by its reason (clause 5): no JavaScript engine answers in its place.
 */
import type {
  NativeElementInfo as ElementInfo,
  NativeSelection as Selection,
} from '@nielspeter/eess/internal'
import {
  nativeAskRead,
  nativeRecipes,
  registerNativeCollector,
  isRecord,
  nativeMember as member,
  nativeRecordHead,
  nativeElementRules,
  nativeLacking,
  nativeMadeHere,
} from '@nielspeter/eess/internal'
import type { NativeAsker } from '@nielspeter/eess/internal'
import type { GherkinFeature, GherkinScenario } from './model.js'
import type { FeatureSet, FeaturesOptions } from './load.js'

const DIALECT = 'eess-gherkin'
/** eess-gherkin's engine, and the form of its answers that is read here (ADR-025 clause 3). */
const ASKER: NativeAsker = { dialect: DIALECT, answers: 1 }
const FROM = '@nielspeter/eess-gherkin'

// Reading the engine's answers without a cast (ADR-005): each reader checks what it is given.

/**
 * Node's own error, as `readdirSync`/`statSync`/`readFileSync` throw it, made from what the engine
 * read (finding 4593): its name stays `Error`, as Node's own does.
 */
class NativeNodeError extends Error {}

/** What the engine's answer must hold, or a refusal that names what it lacked (clause 5). */
function lacking(subject: string, what: string): never {
  return nativeLacking(DIALECT, subject, what)
}

const isStrings = (v: unknown): v is string[] =>
  Array.isArray(v) && v.every((x) => typeof x === 'string')
const KEYWORDS = ['Scenario', 'Scenario Outline', 'Example'] as const

/** A scenario as the engine reads it, every field of `GherkinScenario` checked. */
function isScenario(v: unknown): v is GherkinScenario {
  return (
    isRecord(v) &&
    typeof v['title'] === 'string' &&
    KEYWORDS.some((k) => k === v['keyword']) &&
    typeof v['feature'] === 'string' &&
    typeof v['file'] === 'string' &&
    typeof v['relPath'] === 'string' &&
    typeof v['line'] === 'number' &&
    isStrings(v['tags'])
  )
}

/** A feature as the engine reads it, every field of `GherkinFeature` checked, its scenarios too. */
function isFeature(v: unknown): v is GherkinFeature {
  return (
    isRecord(v) &&
    typeof v['title'] === 'string' &&
    typeof v['file'] === 'string' &&
    typeof v['relPath'] === 'string' &&
    typeof v['line'] === 'number' &&
    isStrings(v['tags']) &&
    Array.isArray(v['scenarios']) &&
    v['scenarios'].every(isScenario)
  )
}

/** A builder's feature set: its root and what it holds. */
function isFeatureSet(v: unknown): v is FeatureSet {
  return (
    isRecord(v) &&
    typeof v['root'] === 'string' &&
    typeof v['features'] === 'function' &&
    typeof v['scenarios'] === 'function'
  )
}

/**
 * `features(options)`, loaded by the engine; the set records the call that made it, and the folder
 * it was made in (bug 0971): its root is that folder, or the `cwd` given, read from it.
 */
export function nativeFeatures(options: FeaturesOptions): FeatureSet {
  const made = nativeMadeHere((shown, cwd) => [
    { ...options, cwd: options.cwd === undefined ? cwd : shown(options.cwd) },
  ])
  const said = nativeAskRead(ASKER, 'features()', {
    op: 'features',
    roots: [...options.roots],
    ...(options.cwd !== undefined ? { root: options.cwd } : {}),
  })
  if (typeof said['error'] === 'string') {
    // Node's own error, as `readdirSync`/`statSync`/`readFileSync` throw it (finding 4593).
    const error = new NativeNodeError(said['error'])
    if (said['code'] !== undefined)
      Object.assign(error, {
        errno: said['errno'],
        code: said['code'],
        syscall: said['syscall'],
        path: said['path'],
      })
    throw error
  }
  const features = said['features'] ?? []
  const parsed =
    Array.isArray(features) && features.every(isFeature)
      ? features
      : lacking('features()', 'feature set')
  const root = said['root']
  const set: FeatureSet = {
    root: typeof root === 'string' ? root : (options.cwd ?? process.cwd()),
    features: () => [...parsed],
    scenarios: () => parsed.flatMap((f) => [...f.scenarios]),
  }
  nativeRecipes.set(set, [{ name: 'features', from: FROM, args: [options], made }])
  return set
}

/** `parseFeature(text, file, relPath)`, read by the engine. */
export function nativeParseFeature(text: string, file: string, relPath: string): GherkinFeature {
  const said = nativeAskRead(ASKER, 'parseFeature()', { op: 'parse', text, file, relPath })
  return isFeature(said) ? said : lacking('parseFeature()', 'feature')
}

/** A builder records how it was made: `scenarios(set)`, the plan's head. */
export function recordBuilder(builder: object, set: FeatureSet): void {
  nativeRecordHead(builder, 'scenarios', FROM, [set])
}

/** Every rule of a `scenarios()` builder, the kernel's over the set's scenarios (the engine's answer, a decline, or the adopter's error). */
const rules = nativeElementRules<GherkinScenario>(ASKER, 'a scenario this set')

/** The scenarios of the builder's feature set, read when the engine asks; a builder with no set is refused under `subject`. */
function scenariosOf(builder: object, subject: string): () => GherkinScenario[] {
  const held = member(builder, 'project')
  const set = isFeatureSet(held) ? held : lacking(subject, 'feature set')
  return () => set.scenarios()
}

/** `.select({ label, identify })`, answered by the engine: the set's own scenarios it admits. */
export function nativeSelect(
  builder: object,
  opts: { label: string; identify: (element: GherkinScenario) => ElementInfo },
): Selection<GherkinScenario> {
  return rules.select(builder, scenariosOf(builder, 'select()'), opts)
}

/** `describeRule()`, answered by the engine from the builder's plan (finding 6053): the kernel's `RuleDescription`, which this package does not re-export. */
export function nativeDescribe(builder: object) {
  return rules.describe(builder)
}

/** The builders this dialect's engine judges: registered by the builder module. */
export function registerScenarioRules(owns: (builder: object) => boolean): void {
  registerNativeCollector(owns, (builder) =>
    rules.collect(builder, (subject) => scenariosOf(builder, subject)),
  )
}
