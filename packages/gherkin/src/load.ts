/**
 * Loading feature files: eess-gherkin-native reads and parses them (`native.ts`); this module is
 * the entry's types and functions.
 */
import type { GherkinFeature, GherkinScenario } from './model.js'
import { nativeFeatures, nativeParseFeature } from './native.js'

export interface FeaturesOptions {
  /** Globs (relative to `cwd`) selecting the `.feature` files to load. */
  readonly roots: readonly string[]
  /** Root the globs resolve against. Defaults to `process.cwd()`. */
  readonly cwd?: string
}

/** The loaded set of feature files — the dialect's "project" object. */
export interface FeatureSet {
  /** Root the set was loaded from. */
  readonly root: string
  /** All parsed feature files, in path order. */
  features(): GherkinFeature[]
  /** All scenarios across the set, in source order. */
  scenarios(): GherkinScenario[]
}

/** Parse one `.feature` source (line grammar; steps/tables stay opaque). */
export function parseFeature(text: string, file: string, relPath: string): GherkinFeature {
  return nativeParseFeature(text, file, relPath)
}

/**
 * Load a set of Gherkin feature files. Walks `roots` from `cwd`, parses each
 * `.feature` with the line grammar, and exposes features/scenarios as
 * first-class elements — the Gherkin dialect's entry point.
 */
export function features(options: FeaturesOptions): FeatureSet {
  return nativeFeatures(options)
}
