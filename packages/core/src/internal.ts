// @nielspeter/eess/internal — family plumbing (ADR-011).
//
// NOT public API. These symbols exist so the sibling dialects can share the
// kernel's engine without each reimplementing it; a consumer writing rules never
// names them, and nothing here is taught by `docs/` or a package README.
//
// The boundary is enforced on this side of the line only: a dialect may import
// from here, and its barrel must never re-export what it finds. It cannot be
// enforced on the consumer's side — a subpath export is published and resolvable
// by anyone, which ADR-011's Enforcement table records as `manual` rather than
// pretending otherwise.
//
// Moving a symbol OUT of here and onto the root is additive. Moving one IN is a
// breaking change and needs a changeset that says so.

export { DECLARE_INSTEAD } from './unsuppressable.js'
export { UNSUPPRESSABLE } from './unsuppressable.js'
export { applyFilters } from './execute-rule.js'
// ADR-024: a dialect whose files are not on disk registers a claimed root's texts, and the waiver
// scan in `applyFilters` reads a claimed file's directives from them, never the disk.
export { registerSourceText } from './source-roots.js'
export { applyFixes } from './apply-fixes.js'
export { byCodepoint } from './violation.js'
export { dedupeConfigFindings } from './dedupe-config-findings.js'
// The emitter's own findings, for a dialect door that must tell "this receipt
// carried no evidence" apart from "this rule matched nothing". They are
// different faults with different remedies, and a door that refuses on the
// second is a false positive — measured: one dead preset glob blocked every fix
// in a run. Internal, not root: an adopter has no reason to mint or classify an
// emitter finding, which is proposal 009's subject.
export { isEmitterFinding, EMITTER_IDS } from './emitter-findings.js'
// The one reader of a preset's `report` mode (bug 0508), for a dialect whose presets take more modes.
export { readReportMode, enginePreset as nativeEnginePreset } from './report.js'
export { isDescribable } from './rule-description.js'
export { isGlobNode, isOpaqueGlob, stampGlobs, negateGlobs, combineGlobs } from './glob-site.js'
export { isRecord, isNullaryCallable } from './type-guards.js'
// One `notExist` condition, built by each dialect with its own violation shape
// (plan 0456). Family plumbing: an adopter writes `.should().notExist()`.
// One `beUniqueBy` condition, the same way (plan 0459): an adopter writes
// `.should().beUniqueBy(…)` on a dialect's builder.
// The selector fault a dialect reports for an absence rule (bug 0460).
export type { SelectorFault } from './vacuity-findings.js'
export { marksOwnEmptyDiscovery, ownsEmptyDiscovery } from './owns-empty-discovery.js'
// Plan 0652: the empty-source rule's one owner, for the dialects' own receipts.
export { untestedRules, edgeCoverageNotice, resetEdgeCoverage } from './edge-coverage.js'
export { registerCacheReset, clearRegisteredCaches } from './cache-registry.js'
export { KeptAnswers as NativeKeptAnswers } from './kept-answers.js'
export type {
  KeptRow as NativeKeptRow,
  KeptQuestion as NativeKeptQuestion,
} from './kept-answers.js'
export { resetCommentSuppression } from './comment-suppression.js'
export { resetStderrGuardForTests } from './stderr.js'
export { selectionMemo } from './selection-memo.js'
export { shallowClone } from './shallow-clone.js'
export { subjectOf } from './violation.js'
export { viewsFor } from './path-universe.js'
// Bug 0257: one suffix resolver, called by eess-md and eess-crossvalidate.
export { violationsEmittedCount } from './report.js'
export { writeStderr } from './stderr.js'

// Watch-mode scheduling and the watch loop, shared by every dialect CLI. Family
// plumbing rather than public API (ADR-011): a consumer writing rules never
// calls this; a dialect's `--watch` does. Unified here because the two copies
// drifted and one of them kept a bug the other had fixed — see `watch.ts`.
export { RunScheduler, watchAndRerun, watchRefused } from './watch.js'
export type { WatchOptions } from './watch.js'

// The dialect-independent halves of CLI config handling — finding the file,
// validating what a loaded module claims, and classifying Node's module-format
// refusal. Family plumbing (ADR-011): a consumer writing rules never calls
// these; every dialect's CLI does, and did so from its own copy until now.
export {
  findConfigFile,
  standIn,
  extractSharedConfig,
  isModuleFormatRefusal,
  isTypeScriptSpecifierMiss,
  enableTypeScriptSpecifierResolution,
  requireRuleFiles,
  exitOnRefusal,
} from './cli-config.js'

// Recursive file discovery for the dialects that read a directory tree rather
// than a TypeScript project (`eess-md`, `eess-crossvalidate`). Each carried its
// own copy at 99% similarity.

// The globs a rule declares, stamped with their origin. Family plumbing — a
// dialect's own rule-declaration layer calls it; a consumer writing rules does not.
export { declaredGlobsOf } from './rule-builder.js'

// Recording exclusion patterns into a builder's state. Family plumbing: the
// dialects' builders call it, a consumer writing rules does not.
export { recordExclusions } from './silent-exclusion.js'

// Applying a rule's predicates to its elements. Family plumbing: the dialects'
// builders call it, a consumer writing rules does not.
export { selectMatching, matchingElements } from './correspondence.js'

// Recording a predicate on a builder, diagnosing one that arrived after
// `.should()`. Family plumbing.
export { recordPredicate } from './predicate.js'

// Running a rule's conditions over its selected elements, carrying the evidence
// count ADR-010 requires. Family plumbing: dialect builders call it.
export { conditionContextFrom } from './condition.js'

// Assembling a rule's English description from what it declared. Family
// plumbing: every dialect builder renders one, a consumer does not.
export { ruleDescriptionOf, ruleDescriptionFrom } from './rule-description.js'
export { combine, negation } from './combinators.js'
export { membership, partition, refuseUndecided, predicateRead, matchedRead } from './undecided.js'
export type { Membership } from './undecided.js'

// The native seam (ADR-025 clause 4; seam build step 6 prototype).
export {
  decline as nativeDecline,
  judged as nativeJudged,
  recorded as nativeRecorded,
  called as nativeCalled,
  passed as nativePassed,
  step as nativeStep,
  madeHere as nativeMadeHere,
  steps as nativeSteps,
  unrecorded as nativeUnrecorded,
  recipes as nativeRecipes,
  toPlan as nativeToPlan,
  chainToPlan as nativeChainToPlan,
  receiptOf as nativeReceiptOf,
  declaredMissingOf,
  lookedOf,
  findingsReceiptOf as nativeFindingsReceipt,
  violationOf as nativeViolationOf,
  clearNative,
  judgeOnCores as nativeJudgeOnCores,
  registerNativeCollector,
  registerDialectBuilders as nativeDialectBuilders,
  outsideRecorded as nativeOutsideRecorded,
  named as nativeNamed,
  probe as nativeProbe,
  isProbing as nativeProbing,
  probeStop as nativeProbeStop,
  countJavaScript as nativeJavaScript,
  countHost as nativeHost,
  registerNativePreset,
  currentHandle as nativeHandle,
  bareAsk as nativeBareAsk,
  nativeRunState,
  written as nativeWritten,
  memberWritten as nativeMemberWritten,
  predicateJudged as nativePredicateJudged,
  isAskedPredicate as nativeIsAsked,
  raisedOf as nativeRaisedOf,
  thrownOf as nativeThrownOf,
  memberWrites as nativeMemberWrites,
  optionsData as nativeOptionsData,
  countReported as nativeCountReported,
  nativeRuleFiles,
  nativeCommandEnded,
  thrownData as nativeThrownData,
  heldData as nativeHeldData,
  nativeCheckAllFinished,
  nativeReportingRun,
  askRead as nativeAskRead,
  askWithHost as nativeAskWithHost,
  withHost as nativeWithHost,
  messageOf as nativeMessageOf,
  recordOf as nativeRec,
  arrayOf as nativeList,
  numbersOf as nativeNums,
  stringsOf as nativeStrs,
  lacking as nativeLacking,
  NativeHostError,
  elementRules as nativeElementRules,
  dataCopy as nativeDataCopy,
  member as nativeMember,
  callIf as nativeCallMethod,
  dialectSubject as nativeSubjectOf,
  recordHead as nativeRecordHead,
  registerHead as nativeRegisterHead,
  headRecorded as nativeHeadRecorded,
  registerPresetRules as nativeRegisterPresetRules,
  presetFinding as nativePresetFinding,
  deferRecipes as nativeDeferRecipes,
  registerEntryMade as nativeRegisterEntryMade,
  adopterWrote as nativeAdopterWrote,
  kernelCall as nativeKernelCall,
  kernelWithoutWaiversInUse as nativeWithoutWaiversInUse,
  kernelDecided as nativeKernelDecided,
} from './native-seam.js'
export { environmentVariable as nativeEnvironmentVariable } from './environment.js'
export type { HostCall as NativeHostCall } from './native-seam.js'
export type { Asker as NativeAsker } from './native-seam.js'
export type { AskedPredicate as NativeAskedPredicate } from './native-seam.js'
export type {
  Step as NativeStep,
  MadeIn as NativeMadeIn,
  PlanContext as NativePlanContext,
  PresetRules as NativePresetRules,
  HeadCall as NativeHeadCall,
} from './native-seam.js'
// The kernel names the dialects' native host glue reads, here so a dialect's own entry need not
// re-export what only its glue imports (eess's `check:family`, finding 4791).
export { ArchConfigError as NativeArchConfigError } from './errors.js'
export { assertsCardinality as nativeAssertsCardinality } from './cardinality.js'
export type {
  ElementInfo as NativeElementInfo,
  Selection as NativeSelection,
} from './correspondence.js'
export type { CollectResult as NativeCollectResult } from './collect-result.js'
export { matchSelections } from './matching.js'
