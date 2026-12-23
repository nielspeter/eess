import { registerSourceText, nativeMadeHere, nativePassed } from '@nielspeter/eess/internal'
import type { NativeMadeIn } from '@nielspeter/eess/internal'
import { ArchConfigError, isArchConfigError } from '@nielspeter/eess'
import type { MdDocument } from './model/document.js'
import { heldBy, loadNatively, nativeDocuments, type CorpusChoice } from './native-documents.js'
import { recordMade } from './native-record.js' // one line: eess's line numbers stay
import { reserveParseMemo } from './model/prose.js'

/**
 * Configuration for a markdown corpus.
 */
export interface CorpusOptions {
  /** Globs (repo-relative, POSIX) selecting the markdown files to load, e.g. `['docs/**']`. */
  readonly roots: readonly string[]
  /**
   * Globs marking frozen folders — historical records held to their own time
   * rather than to today's code.
   *
   * What this actually does, stated after the previous wording was measured
   * false (bug 0253): a frozen document's LINKS are still checked, and its code
   * pointers are excluded from `pointers().areLive()` — so they are not examined
   * at all. They are not "reported but never failed"; nothing reports them.
   * A frozen record also cannot answer a declared relation: `links().haveLiveTargets()`
   * drops a link into one, and `beLinkedBack()` reports it as frozen without it
   * (plan 0406).
   *
   * Omitted, no document is frozen (bug 0497, ADR-022 clause 1): which folders hold
   * history is the caller's to say, so name your project's lifecycle folders, e.g.
   * `frozen: ['**\/completed/**', '**\/archived/**']` (`delivered`, `wont-do`, …).
   *
   * Globs you pass are judged at load (bug 0499): one that can never match a
   * path under `cwd` (a leading `/`, a `../`), or that marks none of the
   * documents the corpus loaded, is refused with an `ArchConfigError`. A folder
   * that holds no record yet is declared in `expectEmptyFrozen`, not removed:
   * removed, a record that lands there later is read as live, and an absence
   * rule over the frozen documents never sees it.
   */
  readonly frozen?: readonly string[]
  /**
   * Globs of files that are not loaded as documents (bug 0673). A matching path stays in
   * `fileIndex`: a link into it resolves, and a fragment on it is reported as not judged,
   * because the corpus did not read it (plan 0404). The only folders never walked are the
   * built-in ones (`node_modules`, `.git`, `dist`, `coverage`, `.output`, `.nuxt`, `.vercel`):
   * a link into one does not resolve.
   */
  readonly ignore?: readonly string[]
  /** Repo root the globs and pointers resolve against. Defaults to `process.cwd()`. */
  readonly cwd?: string
  /**
   * Roots that load no Markdown on purpose: a lane with no records yet, a root that holds code
   * rather than documents (`'src/**'`), or a test fixture that writes only the folder its rule
   * reads. Beside a root that loads, a root that matches no file, or files but no Markdown
   * document (bug 0478), is refused unless it is named here. The declaration expires (ADR-010 §3):
   * a named root that loads a document is refused, so the folder is never silently unexamined once
   * it fills. Each name must be one of `roots`.
   */
  readonly expectEmptyRoots?: readonly string[]
  /**
   * Frozen globs that mark no document on purpose: a lifecycle folder with no record yet
   * (`'**\/wont-do/**'` before anything is filed there). A named glob may mark nothing without being
   * refused. The declaration expires (ADR-010 §3): a named glob that marks a document is refused, so
   * the declaration is dropped once the folder fills. Each name must be one of `frozen` (bug 0499).
   */
  readonly expectEmptyFrozen?: readonly string[]
}

/**
 * A loaded markdown corpus — the "project" handle passed to `docs()`, `links()`,
 * and `pointers()`. Analogous to `project()` (TS) and `diagram()` (Mermaid).
 */
export interface Corpus {
  /** All loaded documents. */
  documents(): MdDocument[]
  /** Repo root the corpus resolves against. */
  readonly root: string
  /** Every file path under the repo root (repo-relative, POSIX) — for pointer/link resolution. */
  readonly fileIndex: ReadonlySet<string>
}

/** The folders `corpus()` never walks: the engine walks the disk and decides what it loads (finding 5956). */
const BUILTIN_IGNORE = ['node_modules', '.git', 'dist', 'coverage', '.output', '.nuxt', '.vercel']

/**
 * Load a markdown corpus. Walks `roots` from `cwd`, parses each `.md` file with
 * GFM enabled, and records frozen membership per file. The full repo file tree
 * is indexed so later phases can resolve code pointers and cross-links.
 */
export function corpus(options: CorpusOptions): Corpus {
  const root = options.cwd ?? process.cwd()
  const walk = { ignoreDirs: BUILTIN_IGNORE } // the engine walks every file under the root, as the index
  // Its call keeps the folder it was made in (bug 0971): a binding of eess-crossvalidate reads the
  // corpus again from its recorded call, in the folder the process stands in by then.
  const madeIn = nativeMadeHere((shown, cwd) => [
    { ...options, cwd: options.cwd === undefined ? cwd : shown(options.cwd) },
  ])
  return recorded(
    assembleCorpus(root, walk, null, options),
    'corpus',
    nativePassed([options]),
    madeIn,
  ) // ADR-025 clause 2: a corpus records the call that loaded it
}

/**
 * Everything a corpus is after its file list is known (plan 0455), decided by eess-md-native (finding
 * 5302): the root checks, which documents load and which are frozen, a text corpus's root and index,
 * and every refusal, eess-md's `ArchConfigError` as the engine words it. The engine reads, parses and
 * holds the documents (finding 4313); `corpus()` has it walk the root, `corpusFromText()` hands the texts.
 */
function assembleCorpus(
  root: string | null,
  walk: { readonly ignoreDirs: readonly string[] } | null,
  files: Readonly<Record<string, string>> | null,
  options: CorpusChoice,
): Corpus {
  const held = loadNatively(root, walk, files, options)
  if (!('ticket' in held)) {
    // Bug 0666: the frozen globs are judged after the texts were read and their total reserved.
    if (held.chars !== undefined) reserveParseMemo(held.chars)
    throw new ArchConfigError(held.subject, held.message)
  }
  // Bug 0666: every text is read before any is parsed, and their total reserved, so the parse memo
  // can hold the whole corpus and a corpus built over it again parses nothing.
  reserveParseMemo(held.chars)
  const documents: MdDocument[] = nativeDocuments(
    held.ticket,
    held.root,
    held.documents,
    files === null ? undefined : (rel) => files[rel] ?? '',
  ) // finding 4313: documents read from the engine
  const loaded: Corpus = {
    documents: () => documents,
    root: held.root,
    fileIndex: new Set(held.fileIndex),
  }
  // Kept so `resolveLink` can say why an existing file was not loaded (plan 0404),
  // and so a pointer's target is read where the corpus read its documents (plan 0455).
  heldBy(loaded, held.ticket)
  return loaded
}

/**
 * Configuration for a corpus built from text. The same as {@link CorpusOptions}, except that
 * `roots` is optional and there is no `cwd`: the files are the map's keys.
 */
export interface TextCorpusOptions {
  /** Globs selecting the documents. Defaults to every `.md` path in `files`. */
  readonly roots?: readonly string[]
  /** As `corpus()`'s `frozen`: no document is frozen unless its folder is named (bug 0497). */
  readonly frozen?: readonly string[]
  /** As `corpus()`'s `ignore`: matching paths stay in the index and are not loaded. */
  readonly ignore?: readonly string[]
  /** As `corpus()`'s `expectEmptyRoots`. */
  readonly expectEmptyRoots?: readonly string[]
  /** As `corpus()`'s `expectEmptyFrozen` (bug 0499): frozen globs that may mark no document yet. */
  readonly expectEmptyFrozen?: readonly string[]
  /**
   * The absolute root documents report in `file`. It must not exist on disk, and it names one text
   * per path for the process: the kernel reads a violating document's waivers from the texts this
   * corpus registers under it (ADR-024). Defaults to `/__eess_text_corpus__/<hash>`, named by the
   * map's content, so equal maps share a root and different maps never collide. Leave it unset unless
   * a test asserts on `file`; a root under or above `/__eess_text_corpus__` is refused.
   */
  readonly root?: string
}

/**
 * A corpus built from text, for tests and for reading records held as text (plan 0455, plan 0632).
 * `files` maps repo-relative POSIX paths to their text: the documents, and any other file a link or
 * pointer names. It is `corpus()` with the walk swapped out, so links, pointers and every rule resolve
 * as they would over the same files on disk, and a waiver directive applies as it would on disk: the
 * corpus registers its texts with the kernel, which reads a violating document's waivers from them
 * (ADR-024).
 *
 * What cannot behave as on disk is refused with an `ArchConfigError`, never silently different:
 * a path that is not one canonical repo-relative path, a path that is also a directory of another,
 * two paths that differ only in letter case (a case-insensitive disk cannot hold both), a path under a
 * directory `corpus()` never walks, and a `root` that exists on disk, is relative, overlaps another
 * text corpus's root, is already used for other texts, or lies under or above `/__eess_text_corpus__`.
 * A pointer rule over it with `externalRoots` is refused too: those roots are read from the real disk,
 * so the test would depend on the checkout it runs in.
 */
export function corpusFromText(
  files: Readonly<Record<string, string>>,
  options?: TextCorpusOptions,
): Corpus {
  const given = nativePassed([files, options])
  if (options === undefined) options = {}
  // The root (the caller's, or named by the map's content), the keys' refusals and the default roots
  // are the engine's (finding 5302).
  const loaded = assembleCorpus(options.root ?? null, null, files, options)
  register(loaded.root, files, options.root !== undefined)
  return recorded(loaded, 'corpusFromText', given) // ADR-025 clause 2: a corpus records the call that loaded it
}

/**
 * Register the texts, so the kernel reads a violating document's waivers from them (ADR-024). The
 * kernel words its refusal. When the caller set `root`, eess-md adds its remedy for a root; when the
 * root is a default one, no root remedy can apply (it is unset already), so the kernel's words stand.
 */
function register(root: string, files: Readonly<Record<string, string>>, rootSet: boolean): void {
  try {
    registerSourceText(root, files)
  } catch (e) {
    if (!isArchConfigError(e)) throw e
    throw new ArchConfigError(
      'corpusFromText',
      rootSet
        ? `corpusFromText: ${e.message} If the cause is the root you set: leave \`root\` unset, so ` +
            `the texts name their own root, or name a root that does not exist and is used for one map only.`
        : `corpusFromText: ${e.message}`,
      { cause: e },
    )
  }
}

/** `made`, recording the entry call that made it (ADR-025 clause 2). */
function recorded(made: Corpus, name: string, args: unknown[], madeIn?: NativeMadeIn): Corpus {
  recordMade(made, name, args, madeIn)
  return made
}
