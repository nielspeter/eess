import type { MdDocument } from './document.js'
import type { AnchorRule, FragmentVerdict } from './anchors.js'

/**
 * Options for resolving a link URL against the repo tree. Covers static-site
 * conventions (VitePress, Docusaurus, MkDocs, GitBook…) generically instead of
 * naming any tool: extensionless links resolve by trying extensions and/or a
 * directory index file.
 */
export interface LinkResolveOptions {
  /**
   * Extensions to try when the URL as written doesn't resolve, e.g. `['.md']`
   * for sites that link `./guide` meaning `./guide.md`. Tried in order.
   */
  readonly tryExtensions?: readonly string[]
  /**
   * Directory index filename to try, e.g. `'index.md'` for sites where
   * `./guide/` (or `./guide`) means `./guide/index.md`.
   */
  readonly tryIndex?: string
  /**
   * Content root for site-absolute links (leading `/`). Static-site generators
   * resolve `/page` against the site's content root, not the repo root — e.g.
   * `rootDir: 'docs'` makes `/guide` mean `docs/guide(.md)`. Repo-root
   * resolution is still tried first, so plain repo-absolute links keep working.
   */
  readonly rootDir?: string
  /**
   * Resolve a link naming a real directory (`./fixed/` or `./fixed`, with or
   * without the trailing slash — both forms occur in this repo's own corpus)
   * even when it has no index file. Correct for a repo-hosted corpus (GitHub,
   * GitLab render a directory link as its listing); wrong for a static-site
   * corpus where a bare directory is not itself a page — there, reach for
   * {@link tryIndex} instead. Off by default: this widens what "resolves"
   * means, and a link resolving that shouldn't is a false green, not a
   * convenience. Default `false`.
   *
   * A link naming a real directory always wins over an unrelated typo — if
   * `./foo` was meant as a deleted `foo.md` but a directory `foo/` happens to
   * exist at that path, it resolves as the directory. Not a new failure mode:
   * GitHub renders that link as the directory listing too, so this only
   * closes the gap between the gate and what the link actually does when
   * followed, it doesn't introduce a new way to be surprised by it.
   *
   * `resolveLink` reports a directory as its own case whatever this says; the
   * option decides whether `resolve()` accepts that case.
   */
  readonly resolveDirectories?: boolean
  /**
   * The renderer's anchor rule, which judges a link's `#fragment` against the headings and HTML
   * anchors of its target (bug 0136). The linking document's renderer's, since a reader stays in
   * one. Default {@link githubAnchors}, github.com's renderer's; pass another for a corpus a
   * different renderer publishes. A fragment is judged on any Markdown file (one the corpus did
   * not load is read for its anchors alone), on a directory's page (`AnchorRule.directoryPages`),
   * and as a line (`#L5`, `#L5-L9`, `#L5C3`) on a file that is not Markdown or after `?plain=1`;
   * anything else is not judged, which `resolve()` reports (bug 0575).
   */
  readonly anchorRule?: AnchorRule
}

/** The parts of a link that resolution reads. Narrower than `MdLink`, so a caller can build one. */
export interface LinkToResolve {
  readonly url: string
  readonly external: boolean
  readonly doc: { readonly relPath: string }
}

/** Why an existing file is not a loaded corpus document. Every reason that applies is listed. */
export type NotInCorpusReason = 'not-markdown' | 'ignored' | 'outside-roots'

/**
 * Where a link points, as one named case (plan 0404). Each case is a different
 * fact with a different remedy, so a rule over links can say which one it met:
 *
 * - `external`: a URL with a scheme or `//`; not resolved against the repo.
 * - `self`: a pure `#anchor` or `?query`, or a path back to the linking document itself.
 * - `document`: an existing, loaded corpus document, whose links are parsed.
 *
 * On `self`, `document`, `not-in-corpus` and `directory`, `fragment` is what the link's `#fragment`
 * found (bugs 0136, 0575), judged by `LinkResolveOptions.anchorRule`: set whenever the URL has a
 * `#`. Each rule decides what it means: `resolve()` reports one that is absent, malformed, out of
 * range or not judged; `haveLiveTargets()`, `beLinkedBack()` and `mentions()` ask about the target
 * and do not read it.
 * - `not-in-corpus`: an existing file the corpus did not load, with every reason.
 * - `directory`: no candidate is a file, but one names a real directory.
 * - `missing`: nothing exists; `tried` lists every candidate, in order.
 */
export type LinkTarget =
  | { readonly kind: 'external' }
  | { readonly kind: 'self'; readonly fragment?: FragmentVerdict }
  | {
      readonly kind: 'document'
      readonly path: string
      readonly doc: MdDocument
      readonly fragment?: FragmentVerdict
    }
  | {
      readonly kind: 'not-in-corpus'
      readonly path: string
      readonly reasons: readonly NotInCorpusReason[]
      readonly fragment?: FragmentVerdict
    }
  | { readonly kind: 'directory'; readonly path: string; readonly fragment?: FragmentVerdict }
  | { readonly kind: 'missing'; readonly tried: readonly string[] }
