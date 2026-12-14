import { type PresetReportOptions } from '@nielspeter/eess'
// ADR-022: a preset is built from the md root's public blocks, as an adopter's rule is.
import type { ArchViolation, Corpus, MdDocument, TaskItemOptions } from '../index.js'
// The root itself, loaded: it registers the engine's call (`native-collect.ts`), which `findState`
// asks; a caller that imports this subpath alone loads nothing else (bug 0711).
import '../index.js'
import { findState as findState$, ledgerStatsOf } from '../native-functions.js'
// The seam's recorder (ADR-025 clause 2, finding 5495): each function records its own call where it
// is defined, as the kernel's exported functions record theirs, however it is imported.
import { nativeCalled, nativeEnginePreset, nativePassed } from '@nielspeter/eess/internal'

const FROM = '@nielspeter/eess-md/rules/ledger'

/** The parsed tree, named through the root's document type rather than a direct `mdast` import. */
type Root = MdDocument['root']

/**
 * `honestyAtClose` — the ledger-reconciliation gate for an engineering corpus.
 *
 * The working method's first firm principle: when an item is finished, every
 * part of it ends as *done*, *done-otherwise*, *deferred to a named home*, or
 * *dropped on purpose* — and the deferral count is said out loud. "Silence is
 * not 'nothing deferred.'" A *done*-item that still carries an undisposed open
 * box has silently lost scope.
 *
 * This preset enforces only the mechanically-knowable slice — the *silent* case.
 * Whether a `deferred→<home>` is *truthful* is Tier-4 judgment for the reviewer.
 * So it is a necessary-not-sufficient floor (form-gated / content-judgment).
 *
 * Three findings: `silent-open-box`, `deferred-none-lie`, `state-folder-mismatch`
 * (see plan 0068 Phase 3). The GFM task boxes are read from mdast (via
 * `collectTaskItems`), so a `- [ ]` in fenced code or a blockquote is excluded
 * for free — no hand-rolled stripping. `deferred: none` summaries and the
 * `State:` header token are unambiguous prose lines, scanned from the source.
 *
 * **Expressed through the builder DSL** (bug 0131, closed by plan 0101 Phase 1):
 * previously this preset hand-iterated `corpus.documents()` directly, calling
 * no `RuleBuilder`/`TerminalBuilder` at all — invisible to every kernel-level
 * guarantee, including the ADR-010 evidence gate the fold (plan 0088) landed.
 * `docs(corpus)` and `taskItems(corpus)` already existed and already
 * `extends RuleBuilder<T, Corpus>` — the detection logic below is unchanged
 * from the pre-fold version (same regexes, same `findState`/`isDoneItem`
 * helpers, same messages), only its *iteration* now goes through the DSL, so
 * this preset inherits the fold's fail-closed floor like every sibling
 * builder-based rule already does.
 */
export interface HonestyAtCloseOptions extends PresetReportOptions {
  /**
   * Path segments that mark a document as *done* (in addition to a terminal
   * `State:` token in its header). Default: the common terminal folders.
   */
  readonly doneFolders?: readonly string[]
  /** Board/index basenames that are not items and are never scanned. */
  readonly boardFiles?: readonly string[]
  /**
   * When `true`, items close *in place* rather than moving to a done-folder, so
   * the "a `State: Done` item must sit in a done-folder" half of the placement
   * check is disabled. Default `false`.
   */
  readonly closeInPlace?: boolean
  /**
   * The full `State:` vocabulary this corpus uses. A token outside it is
   * **reported** (`ledger/unknown-state`), not ignored. A bug-shaped lane passes its own,
   * e.g. `['Draft', 'Ready', 'Fixed', 'Rejected', 'Parked']`.
   *
   * **Declare it together with {@link terminalStates}, or omit both** for the plan lane's
   * defaults. One alone throws an `ArchConfigError` (bug 0284).
   */
  readonly states?: readonly string[]
  /**
   * Which of {@link states} mean *closed*; a bug lane passes `['Fixed', 'Rejected']`.
   * Members are treated as known states whether or not they also appear in {@link states}.
   *
   * **Declare it together with {@link states}, or omit both** for the defaults
   * (`['Done', "Won't-do"]`). One alone throws an `ArchConfigError` (bug 0284).
   */
  readonly terminalStates?: readonly string[]
  /**
   * Declare that this corpus may legitimately hold zero non-board documents
   * right now — a freshly-bootstrapped lane before its first real item is
   * authored (e.g. a `kit/`-seeded `work/plans/` containing only
   * `ROADMAP.md`). Default `false`: an empty non-board selection is treated
   * as a dead selector (wrong glob, broken `boardFiles`) and reported.
   *
   * This is a genuine, caller-declared claim, not something `honestyAtClose`
   * can infer — nothing else in the corpus distinguishes "nothing authored
   * yet" from "the selector broke." Per ADR-010 it **expires**: the day a
   * real document appears, `examined > 0` while this is still declared `true`
   * is itself reported ("the declaration has expired"), so remove it once
   * the lane has real content.
   *
   * It does not cover a corpus that loaded no document at all: that is an
   * empty source, which outranks every declaration (ADR-010 §3, plan 0456). A
   * lane needs at least its board file on disk.
   */
  readonly expectEmptyHeaders?: boolean
  /**
   * Box marks beyond GFM's `[ ]` and `[x]`, each declared open, done or unjudged (plan 0454, bug
   * 0525): a declared open mark is an open box and needs a disposition like `[ ]`; a declared done
   * mark is a closed box; a declared unjudged mark is neither, and no rule here judges it. An
   * undeclared mark in a done record is a finding. Pass the same object you pass to `taskItems()`.
   */
  readonly marks?: TaskItemOptions['marks']
  /**
   * The label a record's state is written under. Default `State`. A corpus that
   * writes `**Status:** Done` passes `label: 'Status'` (bug 0444).
   */
  readonly label?: string
  /** Other labels read as the state, beside {@link label}: `aliases: ['Status']`. */
  readonly aliases?: readonly string[]
}

/**
 * The `State:` token in the header region, with its line — one scan, shared by
 * the done-item test and the placement check so the two cannot disagree about
 * what a document says it is.
 */
export function findState(
  text: string,
  vocabulary: readonly string[],
  root?: Root,
  labels?: readonly string[],
): { state?: string; raw: string; line: number } | null {
  const given = nativePassed([text, vocabulary, root, labels])
  if (labels === undefined) labels = ['State']
  return nativeCalled('findState', FROM, given, () => findState$(text, vocabulary, root, labels))
}

/**
 * Run the honesty-at-close gate over a corpus. Throws `ArchRuleError` on any
 * finding. Placement is checked on every item; ledger reconciliation only on
 * done-items (the inverse of the frozen-folder exemption).
 *
 * Three builder-based rules, merged: header state↔folder (`docs()`), silent
 * open boxes (`taskItems()`, filtered to done-items), and the deferred-none
 * lie (`docs()`, filtered to done-items carrying a deferred-disposed box).
 *
 * **Emptiness declarations, and why each is shaped the way it is** (bug 0131
 * follow-up, six-persona review before this landed): `.expectEmpty()` is only
 * a sound fail-closed gate when the thing that decides *whether* to declare
 * it is independent of the predicate the declaration would otherwise let
 * pass silently. Two designs were tried and rejected for this reason:
 *
 * 1. Peeking the exact same selection each rule gates (`.select()` on
 *    `openBoxesOnDoneItems`/`doneItemsWithDeferredBox` themselves) before
 *    conditionally declaring `.expectEmpty()`. This *reads* as a live check
 *    but is circular: the peek and the real run filter the identical
 *    elements through the identical predicates with nothing in between, so
 *    the declaration is always self-consistent and can never expire — it
 *    provides zero protection against exactly the corruption class ADR-010
 *    exists to catch, for either rule.
 * 2. Gating on `terminalStates.length === 0` alone. Correct for the
 *    always-structurally-empty `proposals` lane, but too narrow: it doesn't
 *    cover a plan/bug lane's own test fixtures that legitimately have zero
 *    done-items in a given run (e.g. a single-document fixture testing an
 *    unrelated placement rule).
 * 3. Gating both rules on one coarse "any done item exists in this corpus"
 *    signal. Independent of the right predicate, but the wrong *scope*: most
 *    done items carry zero open boxes and zero deferred boxes — that's the
 *    normal, healthy, permanent state for a reconciled item, not a corner
 *    case — so "a done item exists" routinely holds while the real selection
 *    (open boxes on it, or a deferred box on it) is legitimately empty. That
 *    false-positived on the project's own `fixed/green-bug-closed.md` fixture
 *    (a done item with one already-checked box, no open boxes at all).
 *
 * The fix: peek `openTaskItems` once (`taskItems(corpus).that().areOpen()`,
 * a purely structural filter, no done-item check), then derive each rule's
 * own emptiness signal from *that*, narrowed to what the rule actually
 * selects, while staying independent of the specific predicate/function
 * being protected:
 *
 * - `silentOpenBoxViolations` is gated by `belongsToADoneItem`. Its peek
 *   (`anyOpenBoxOnADoneItem`) calls `isDoneItem` on `openTaskItems` directly
 *   — not through `belongsToADoneItem` — so a corruption of that predicate
 *   specifically doesn't also blind the peek.
 * - `deferredLieViolations`'s selection adds `hasDeferredDisposedBox` (which
 *   walks each done document's own mdast via a separate
 *   `collectTaskItems(doc.root, { marks, source })` call) on top of `isDoneItemPredicate`. Its
 *   peek (`anyDeferredDisposedBoxOnADoneItem`) instead re-tests
 *   `openTaskItems` (a different traversal) against the same
 *   `DEFERRED_DISPOSITION_RE` constant `hasDeferredDisposedBox` uses — so a
 *   corruption of `hasDeferredDisposedBox`'s own body doesn't blind this
 *   peek either.
 *
 * Both peeks share `isDoneItem` and the underlying `collectTaskItems` box
 * collection with the very selections they protect — a corruption isolated to
 * either would defeat both peek and real selection identically, uniformly,
 * for every lane. This is a real residual gap, not a narrow one: verified by
 * sabotaging `isDoneItem` against this repo's own real corpus during bug
 * 0131's round-2 review, which produced **zero violations, exit 0** — not a
 * partial miss. `headerStateCondition` does **not** independently backstop
 * this (an earlier draft of this comment claimed it "would likely also
 * surface through `headerViolations`" — false: `headerStateCondition` never
 * calls `isDoneItem`, it recomputes the folder half of the same determination
 * inline, so it only catches a corruption if a live state/folder mismatch
 * already exists in the scanned corpus, which it usually doesn't).
 *
 * `honestyAtClose` itself can't close this gap generically — a corpus with
 * zero done-items is legitimate on a freshly-bootstrapped lane's first day,
 * so a library-level "zero done-items across the whole call is always wrong"
 * assertion would be exactly the false-positive class `expectEmptyHeaders`
 * exists to avoid. What closes it is caller knowledge: **a corpus with an
 * established history should assert its own "zero done-items is never
 * legitimate here" claim on top.** `scripts/check-ledger.mjs` (this repo's
 * own wiring) does exactly that — 0 done-items summed across every lane fails
 * the build, because this repo has carried done-items in every
 * terminal-states lane for its entire history. A `kit/`-seeded caller with no
 * history yet should not copy that assertion verbatim; it becomes true, and
 * worth adding, once the corpus has one.
 *
 * `headerViolations` gets no computed declaration — nothing in the corpus
 * can tell "no non-board documents authored yet" apart from "the selector
 * broke." Callers who know the former is legitimate (a freshly-bootstrapped
 * lane) opt in explicitly via {@link HonestyAtCloseOptions.expectEmptyHeaders}.
 */
export function honestyAtClose(corpus: Corpus, options?: HonestyAtCloseOptions): ArchViolation[] {
  const given = nativePassed([corpus, options])
  if (options === undefined) options = {}
  // Judged whole by eess-md's engine (finding 5209): its refusals, its rules and their merged
  // receipt are the engine's, handed back as this merge's receipt (`registerNativePreset`), for the
  // call recorded here (finding 5495).
  void corpus
  return nativeEnginePreset('honestyAtClose', FROM, given, options)
}

/** What a {@link honestyAtClose} run actually examined. */
export interface LedgerStats {
  /** Documents considered (board files excluded). */
  readonly scanned: number
  /**
   * …of which carry a `State:` line the declared vocabulary can read: the first, so a record whose
   * state lines disagree (`ledger/states-disagree`) is counted here too, by its first line.
   */
  readonly withReadableState: number
  /** …of which carry a `State:` line whose value is not in the vocabulary. */
  readonly unreadableState: number
  /** …of which are *done* — by folder or by terminal state — and so ledger-checked. */
  readonly doneItems: number
}

/**
 * The denominator, computed by the preset itself.
 *
 * `withReadableState` is the number nobody could see when bug 0119 happened: the
 * placement check had never examined a document, and every summary line in the
 * repo reported a healthy done-count derived purely from folder membership. A
 * caller that prints this cannot be blind and green at the same time — if the
 * region assumption drifts from the corpus again, this drops and says so.
 *
 * Callers must not re-derive it. `check-ledger.mjs` did, with a copy of the very
 * expression 0119 removed, and its copy disagreed with the preset on 56 of 56
 * records while heading a section captioned "so a green is provably non-vacuous".
 *
 * Pure read-only counting, not a rule — no evidence gate applies here.
 */
export function ledgerStats(corpus: Corpus, options?: HonestyAtCloseOptions): LedgerStats {
  const given = nativePassed([corpus, options])
  if (options === undefined) options = {}
  return nativeCalled('ledgerStats', FROM, given, () => {
    const stats = ledgerStatsOf(corpus, options)
    return {
      scanned: count(stats, 'scanned'),
      withReadableState: count(stats, 'withReadableState'),
      unreadableState: count(stats, 'unreadableState'),
      doneItems: count(stats, 'doneItems'),
    }
  })
}

/** One count of the engine's `ledgerStats` answer. */
function count(stats: unknown, key: string): number {
  const n: unknown =
    stats !== null && typeof stats === 'object' ? Reflect.get(stats, key) : undefined
  if (typeof n !== 'number') throw new TypeError(`eess-md-native ledgerStats(): no ${key}`)
  return n
}
