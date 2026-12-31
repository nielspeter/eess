// The native seam (ADR-025 clause 4): every eess-md rule is judged by eess-md-native.
import './native-collect.js'
// @nielspeter/eess-md — the Markdown dialect of the eess family.
//
// Validates a repo's markdown corpus against the shared @nielspeter/eess kernel:
// documents have the sections/tables they should, cross-links resolve, and code
// pointers ground against real files. The opinionated ADR gate ships separately
// from `@nielspeter/eess-md/rules/adr`.

// Corpus loader
export type { CorpusOptions, Corpus, TextCorpusOptions } from './corpus.js'

// Kernel re-exports (plan 0089 — standalone sufficiency): every kernel
// symbol this package's own sources import, so a caller writing a custom
// rule/preset against @nielspeter/eess-md (the same way rules/ledger.ts and
// rules/adr.ts do internally) never needs a second, direct
// @nielspeter/eess install.
export type {
  Predicate,
  Undecided,
  Condition,
  ConditionContext,
  ArchFix,
  // Plan 0550: `beLinked({ fix })` names the records as a selection, which a caller builds.
  Selection,
  // Plan 0580: `links().select()` takes an `identify` that returns one.
  ElementInfo,
  PresetReportOptions,
  PresetBaseOptions,
  SilentExclusion,
} from '@nielspeter/eess'
export {
  RuleBuilder,
  // ADR-028 clause 6: what the finding for an exclusion that excludes nothing tells an author to write.
  silent,
  // Bug 0276, second pass. `finishPreset` was already here; its siblings were
  // not, so a standalone consumer could finish a preset and neither report
  // without throwing nor catch what the seam throws. ADR-008 names
  // `reportViolations` as the one emitter, and ADR-014's configuration findings
  // arrive as an `ArchConfigError` a caller has to recognise.
  // Bug 0284: `honestyAtClose` throws it for a half-declared vocabulary.
  ArchConfigError,
  // Plan 0455: `corpusFromText` refuses a waiver by the kernel's own parse.
  // Plan 0456: the location predicates now declare their globs.
} from '@nielspeter/eess'
// Plan 0456: `and`/`or` beside `not`, so a selection can be composed from this
// package alone (block 6's recipe: every page claimed by one selection, none by
// two). `check:family` cannot ask for them: this package's source does not use
// them.
// The glob types the location predicates declare and `RuleBuilder.globs()` returns, as eess-ts's
// root has them.
export type { GlobNode, GlobSite } from '@nielspeter/eess'
// The document predicates, for `satisfy()` and the combinators. The same names
// exist on eess-ts's root with a different anchor: eess-md matches a path
// relative to the corpus's `cwd` (`'guides/**'`), eess-ts an absolute one
// (`'**/guides/**'`).
// Plan 0457: frozenness as each rule's choice, and the section predicate. ADR-023: the plain
// `haveSection` is the condition below, so its predicate twin takes the prefix.
// Plan 0457: a document predicate lifted onto any element that carries its document.
// Plan 0503: a section predicate lifted onto any element on a line of its document, the section
// predicates it takes (noun-first: their callers are lifts, where a bare verb would not say what is
// selected), and an element's text matched against the caller's own pattern.
// Plan 0636: the predicates behind the sections() holding methods, for inSections() and satisfy().
// `correspondence`/`CorrespondenceBuilder`: not touched by this package's
// OWN source (so the family.rules.ts code-import scan can't see this gap —
// review found it manually), but this README's own "Binding a spec table to
// code" example, and docs/markdown.md's equivalent, both teach
// `rows()` + `correspondence()` as the flagship way to bind a markdown table
// to code — without this re-export, that documented example does not
// compile against @nielspeter/eess-md alone, the exact second-install this
// plan exists to close.
export { CorrespondenceBuilder } from '@nielspeter/eess'
// ADR-014's receipt: this package's own rules merge with it, so a standalone
// `eess-md` consumer must reach it without a second kernel install (plan 0089).
//
// Bug 0276: the merge was here and the CONSTRUCTOR was not, which is the same
// gap the other way round. A consumer handed a receipt could combine two and not
// build one. Import-driven `check:family` owed nothing here either.
export type { CollectResult } from '@nielspeter/eess'
// …and the types of their arguments. Re-exporting the FUNCTION and not its
// options left an eess-md user able to call `correspondence()` and unable to
// name what they pass it — the same callable-but-unnameable defect the kernel
// was fixed for, one package out. `check:family` cannot see it: it is
// import-driven, and md's source never imports these names.
export type { CorrespondenceOptions, RelationSpec, KeyBy } from '@nielspeter/eess'

// Document model
export type { MdDocument, MdSection, MdTable, MdCodeBlock } from './model/document.js'
export type { MdRow, ColumnSpec, RowMatchOptions, RowMatchMode } from './model/rows.js'
export type { ArchViolation } from './model/violation.js'

// Entry points
export { DocsRuleBuilder } from './builders/docs.js'
export { LinkRuleBuilder, ONE_READING_LINK, UNREAD_LINK } from './builders/links.js'
export type { MdLink } from './builders/links.js'
export type { MdLinkBlock, MdLinkDefinition } from './model/links.js'
export type { LinkResolveOptions } from './conditions/resolve.js'
// Plan 0624: one document's field value, as `haveField` decides it.
import type { FieldReading, FieldReadingOptions } from './model/field-verdict.js'
export type { FieldReading, FieldReadingOptions } // one declaration of the module (finding 4834)
import { resolveFieldValue as resolveFieldValue$ } from './native-functions.js'
export type { LinkTarget, LinkToResolve, NotInCorpusReason } from './model/resolve-link.js'
export type { AnchorRule, FragmentVerdict, NotJudgedReason } from './model/anchors.js'
export { FRAGMENT_NOT_JUDGED } from './conditions/resolve.js'
export { PointerRuleBuilder } from './builders/pointers.js'
export type { MdPointer } from './builders/pointers.js'
export type { PointerResolveOptions } from './conditions/pointer-resolve.js'
export { RowsRuleBuilder } from './builders/rows.js'
// Plan 0496: sections as elements, so a rule runs inside each matching section.
export { SectionRuleBuilder } from './builders/sections.js'
export type {
  MdSectionElement,
  SubsectionOptions,
  SectionTableOptions,
  SectionCodeBlockOptions,
} from './builders/sections.js'
export { TaskItemRuleBuilder } from './builders/task-items.js'
export type { MdTaskItem } from './builders/task-items.js'
export type { MdTaskItemRef, BoxMarkState, TaskItemOptions } from './model/task-items.js'
export { UNDECLARED_BOX_MARK, MALFORMED_BOX } from './builders/box-mark-findings.js'
// Plan 0539: a match of the caller's pattern in a document's text, and whether it is a link.
export { MentionRuleBuilder, UNREAD_MENTION } from './builders/mentions.js'
export { MENTION_FIX_CONFIG } from './conditions/be-linked.js'
export type { BeLinkedOptions, MentionFix } from './conditions/be-linked.js'
export type { MdMention, MdUnreadMention, MentionOptions } from './builders/mentions.js'
export type {
  MdMentionLink,
  MdMentionMatch,
  MdMentionRef,
  MdMentionSpan,
  MentionReading,
  UnreadMentionRef,
} from './model/mentions.js'
export type { UnreadCause } from './model/phrasing.js'
export type { SelfMentionKeys, TitleLinkOptions } from './predicates/mentions.js'
export { TermRuleBuilder } from './builders/vocabulary.js'
// Plan 0468: a labelled value in the forms the caller names, and the helpers that cut one.
export type { FieldForm, FieldOptions, FieldRegion } from './model/fields.js'
// Plan 0469: `docs().haveField()`, a document has a value.
export type { HaveFieldOptions } from './builders/have-field.js'
// Plan 0495: `docs().should().agreeWithFolder()`, a value agrees with its folder. `Direction` is the
// kernel's, re-exported so a caller names it from this package alone (plan 0089).
export type { AgreeWithFolderOptions, FolderGroup } from './conditions/agree-with-folder.js'
// Plan 0556: `docs().should().agreeWithPath()`, a value agrees with the document's own path.
export type { AgreeWithPathOptions } from './conditions/agree-with-path.js'
export type { Direction } from '@nielspeter/eess'
// ADR-021: the predicate form, for `satisfy()`, the combinators and a lift onto other elements.
// Plan 0412: a code block parses with the parser the caller names.
export { DEFAULT_CODE_BLOCK_BUDGET } from './model/code-block-parse.js'
export type {
  CodeBlockVerdict,
  CodeBlockCanary,
  CodeBlockParser,
  CodeBlockBudget,
  ParseCodeBlocksOptions,
  ParsedCodeBlock,
  ParsedCodeBlocks,
  CodeBlockInstrumentFailure,
} from './model/code-block-parse.js'
export { CodeBlockRuleBuilder, CODE_BLOCK_PARSER_INSTRUMENT } from './builders/code-blocks.js'
export type { Vocabulary, VocabularyOptions, MdTerm, TermsOptions } from './builders/vocabulary.js'

// Conditions (for composing custom rules / presets)
export type { HaveTableOptions, HaveSectionOptions } from './conditions/structure.js'
export type { HaveTableRowsOptions } from './conditions/table-rows.js'

// ADR-025 clause 2: the root module records each function it exports, so a test or a caller
// importing it from `src` makes the plan the package's entry makes (`native-record.ts`).
import { namedEntry, recordedEntry } from './native-record.js'
// An anchor rule a caller passes as it is (`anchorRule: githubAnchors`): named, as `cleanValue` is.
import { githubAnchors as githubAnchors$ } from './native-functions.js'
export const githubAnchors = namedEntry('githubAnchors', githubAnchors$)
import { corpus as corpus$ } from './corpus.js'
export const corpus = recordedEntry('corpus', corpus$)
import { corpusFromText as corpusFromText$ } from './corpus.js'
export const corpusFromText = recordedEntry('corpusFromText', corpusFromText$)
import { finishPreset as finishPreset$ } from '@nielspeter/eess'
export const finishPreset = finishPreset$ // the kernel's, which records its own call (finding 4281)
import { generateCodeFrame as generateCodeFrame$ } from '@nielspeter/eess'
export const generateCodeFrame = generateCodeFrame$ // the kernel's, which records its own call (finding 4281)
import { not as not$ } from '@nielspeter/eess'
export const not = not$ // the kernel's, which records its own call (finding 4281)
import { dispatchRule as dispatchRule$ } from '@nielspeter/eess'
export const dispatchRule = dispatchRule$ // the kernel's, which records its own call (finding 4281)
import { validateOverrides as validateOverrides$ } from '@nielspeter/eess'
export const validateOverrides = validateOverrides$ // the kernel's, which records its own call (finding 4281)
import { reportViolations as reportViolations$ } from '@nielspeter/eess'
export const reportViolations = reportViolations$ // the kernel's, which records its own call (finding 4281)
import { isArchConfigError as isArchConfigError$ } from '@nielspeter/eess'
export const isArchConfigError = isArchConfigError$ // the kernel's, which records its own call (finding 4281)
import { parseExclusionComments as parseExclusionComments$ } from '@nielspeter/eess'
export const parseExclusionComments = parseExclusionComments$ // the kernel's, which records its own call (finding 4281)
import { globNode as globNode$ } from '@nielspeter/eess'
export const globNode = globNode$ // the kernel's, which records its own call (finding 4281)
import { and as and$ } from '@nielspeter/eess'
export const and = and$ // the kernel's, which records its own call (finding 4281)
import { or as or$ } from '@nielspeter/eess'
export const or = or$ // the kernel's, which records its own call (finding 4281)
import { resideInFolder as resideInFolder$ } from './predicates/document.js'
export const resideInFolder = recordedEntry('resideInFolder', resideInFolder$)
import { resideInFile as resideInFile$ } from './predicates/document.js'
export const resideInFile = recordedEntry('resideInFile', resideInFile$)
import { haveNameMatching as haveNameMatching$ } from './predicates/document.js'
export const haveNameMatching = recordedEntry('haveNameMatching', haveNameMatching$)
import { areFrozen as areFrozen$ } from './predicates/document.js'
export const areFrozen = recordedEntry('areFrozen', areFrozen$)
import { areLive as areLive$ } from './predicates/document.js'
export const areLive = recordedEntry('areLive', areLive$)
import { predicateHaveSection as predicateHaveSection$ } from './predicates/document.js'
export const predicateHaveSection = recordedEntry('predicateHaveSection', predicateHaveSection$)
import { inDocuments as inDocuments$ } from './predicates/in-documents.js'
export const inDocuments = recordedEntry('inDocuments', inDocuments$)
import { inSections as inSections$ } from './predicates/in-documents.js'
export const inSections = recordedEntry('inSections', inSections$)
import { sectionsNamed as sectionsNamed$ } from './predicates/section.js'
export const sectionsNamed = recordedEntry('sectionsNamed', sectionsNamed$)
import { sectionsAtDepth as sectionsAtDepth$ } from './predicates/section.js'
export const sectionsAtDepth = recordedEntry('sectionsAtDepth', sectionsAtDepth$)
import { sectionsWithSubsection as sectionsWithSubsection$ } from './predicates/section.js'
export const sectionsWithSubsection = recordedEntry(
  'sectionsWithSubsection',
  sectionsWithSubsection$,
)
import { sectionsInSection as sectionsInSection$ } from './predicates/section.js'
export const sectionsInSection = recordedEntry('sectionsInSection', sectionsInSection$)
import { sectionsWithContent as sectionsWithContent$ } from './predicates/section.js'
export const sectionsWithContent = recordedEntry('sectionsWithContent', sectionsWithContent$)
import { sectionsWithCodeBlock as sectionsWithCodeBlock$ } from './predicates/section.js'
export const sectionsWithCodeBlock = recordedEntry('sectionsWithCodeBlock', sectionsWithCodeBlock$)
import { sectionsWithListItem as sectionsWithListItem$ } from './predicates/section.js'
export const sectionsWithListItem = recordedEntry('sectionsWithListItem', sectionsWithListItem$)
import { sectionsWithLink as sectionsWithLink$ } from './predicates/section.js'
export const sectionsWithLink = recordedEntry('sectionsWithLink', sectionsWithLink$)
import { sectionsWithCodePointer as sectionsWithCodePointer$ } from './predicates/section.js'
export const sectionsWithCodePointer = recordedEntry(
  'sectionsWithCodePointer',
  sectionsWithCodePointer$,
)
import { predicateHaveTextMatching as predicateHaveTextMatching$ } from './predicates/text.js'
export const predicateHaveTextMatching = recordedEntry(
  'predicateHaveTextMatching',
  predicateHaveTextMatching$,
)
import { correspondence as correspondence$ } from '@nielspeter/eess'
export const correspondence = correspondence$ // the kernel's, which records its own call (finding 4281)
import { collectResult as collectResult$ } from '@nielspeter/eess'
export const collectResult = collectResult$ // the kernel's, which records its own call (finding 4281)
import { mergeCollectResults as mergeCollectResults$ } from '@nielspeter/eess'
export const mergeCollectResults = mergeCollectResults$ // the kernel's, which records its own call (finding 4281)
import { hasEvidence as hasEvidence$ } from '@nielspeter/eess'
export const hasEvidence = hasEvidence$ // the kernel's, which records its own call (finding 4281)
import { matchTableRows as matchTableRows$ } from './native-functions.js'
export const matchTableRows = recordedEntry('matchTableRows', matchTableRows$)
import { docs as docs$ } from './builders/docs.js'
export const docs = recordedEntry('docs', docs$)
import { links as links$ } from './builders/links.js'
export const links = recordedEntry('links', links$)
import { resolveLink as resolveLink$ } from './native-functions.js'
export const resolveLink = recordedEntry('resolveLink', resolveLink$)
// `resolveFieldValue$`: imported with its types above, eess's one declaration of the module (finding 4834)
export const resolveFieldValue = recordedEntry('resolveFieldValue', resolveFieldValue$)
import { pointers as pointers$ } from './builders/pointers.js'
export const pointers = recordedEntry('pointers', pointers$)
import { presentExternalRoots as presentExternalRoots$ } from './native-functions.js'
export const presentExternalRoots = recordedEntry('presentExternalRoots', presentExternalRoots$)
import { rows as rows$ } from './builders/rows.js'
export const rows = recordedEntry('rows', rows$)
import { sections as sections$ } from './builders/sections.js'
export const sections = recordedEntry('sections', sections$)
import { taskItems as taskItems$ } from './builders/task-items.js'
export const taskItems = recordedEntry('taskItems', taskItems$)
import { collectTaskItems as collectTaskItems$ } from './native-functions.js'
export const collectTaskItems = recordedEntry('collectTaskItems', collectTaskItems$)
import { mentions as mentions$ } from './builders/mentions.js'
export const mentions = recordedEntry('mentions', mentions$)
import { collectMentions as collectMentions$ } from './native-functions.js'
export const collectMentions = recordedEntry('collectMentions', collectMentions$)
import { areInTitleLinks as areInTitleLinks$ } from './predicates/mentions.js'
export const areInTitleLinks = recordedEntry('areInTitleLinks', areInTitleLinks$)
import { areLinked as areLinked$ } from './predicates/mentions.js'
export const areLinked = recordedEntry('areLinked', areLinked$)
import { areSelfMentions as areSelfMentions$ } from './predicates/mentions.js'
export const areSelfMentions = recordedEntry('areSelfMentions', areSelfMentions$)
import { vocabulary as vocabulary$ } from './builders/vocabulary.js'
export const vocabulary = recordedEntry('vocabulary', vocabulary$)
import { terms as terms$ } from './builders/vocabulary.js'
export const terms = recordedEntry('terms', terms$)
import { fields as fields$ } from './builders/vocabulary.js'
export const fields = recordedEntry('fields', fields$)
import { cleanValue as cleanValue$ } from './native-functions.js'
// A cut a caller passes as it is (`value: cleanValue`): named as the entry exports it, so a plan says
// which cut it is.
export const cleanValue = namedEntry('cleanValue', cleanValue$)
import { untilDelimiter as untilDelimiter$ } from './native-functions.js'
export const untilDelimiter = recordedEntry('untilDelimiter', untilDelimiter$)
import { longestOf as longestOf$ } from './native-functions.js'
export const longestOf = recordedEntry('longestOf', longestOf$)
import { predicateHaveField as predicateHaveField$ } from './builders/have-field.js'
export const predicateHaveField = recordedEntry('predicateHaveField', predicateHaveField$)
import { parseCodeBlocks as parseCodeBlocks$ } from './native-functions.js'
export const parseCodeBlocks = recordedEntry('parseCodeBlocks', parseCodeBlocks$)
import { codeBlocks as codeBlocks$ } from './builders/code-blocks.js'
export const codeBlocks = recordedEntry('codeBlocks', codeBlocks$)
import { haveSection as haveSection$ } from './conditions/structure.js'
export const haveSection = recordedEntry('haveSection', haveSection$)
import { haveTable as haveTable$ } from './conditions/structure.js'
export const haveTable = recordedEntry('haveTable', haveTable$)
import { haveTitle as haveTitle$ } from './conditions/structure.js'
export const haveTitle = recordedEntry('haveTitle', haveTitle$)
import { haveTableRowsSatisfying as haveTableRowsSatisfying$ } from './conditions/table-rows.js'
export const haveTableRowsSatisfying = recordedEntry(
  'haveTableRowsSatisfying',
  haveTableRowsSatisfying$,
)
