# Bug 1292: the documentation site does not build, and no workflow tries

## Status

- **State:** Draft. Reproduced by `npm run docs:build` at e52a2a236.
- **Severity:** Low. No site is published, so nobody meets the failure but whoever runs the script. It stands in the way of [bug 0180](./0180-the-documentation-site-the-shipped-readmes-link-to-is-404.md), which has the site published.
- **Origin:** self-found, by building the site once for the page [Migrating to 2.0](../../docs/migrating-to-2.0.md)
- **Reported:** 2026-12-31

## Symptom

```
[vite:vue] [plugin vite:vue] docs/manifesto.md (368:68): Element is missing end tag.
```

`npm run docs:build` exits 1 after 4 s, and writes no site.

## Cause

There are two, one behind the other:

1. **A tag in prose.** `docs/manifesto.md:414` says that eess-ts "does not parse Vue SFC `<script>` blocks", and has no backticks around the tag. VitePress hands the page to Vue as a template, where `<script>` opens an element that nothing closes. (Vue's line 368 is a line of the page as VitePress has rendered it.)
2. **Links out of `docs/`.** With backticks around that word, in a copy, the build stops at `206 dead link(s) found`: 157 lead to `work/`, 48 to `adr/` and one to `skills/`. They are right in the repository and on GitHub, and `check:corpus` holds them. VitePress knows only the pages under `docs/`, and `docs/.vitepress/config.ts` sets no `ignoreDeadLinks` and no rewrite.

The sentence, the script and the site's configuration are all in the repository's first commit, 9ec8f0617 of 2026-07-06, so by reading it has failed since then. It was not run at that commit. No workflow and no gate runs the script: `check:docs-code` compiles the examples, and `check:corpus` follows the links.

## What a reader gets today

- **Of the site, nothing.** `https://nielspeter.github.io/eess/` and `/getting-started` answered 404 on 2026-12-31, and GitHub Pages is off for the repository, as [bug 0180](./0180-the-documentation-site-the-shipped-readmes-link-to-is-404.md) found it.
- **On GitHub, the pages as they are meant.** The sentence is shown with its `<script>`, and the links work. That is where the READMEs send a reader now.

## What would mend it

Backticks around the tag, and a decision about the links: `ignoreDeadLinks` for what lies outside `docs/`, or rewriting those links to github.com as the site is built, which leaves the reader of the site no dead one. The build then belongs in CI, or the next tag in prose stops it again. All three are wanted only if [bug 0180](./0180-the-documentation-site-the-shipped-readmes-link-to-is-404.md) is decided for a site. If it is decided against one, the script and `docs/.vitepress/` can go instead.
