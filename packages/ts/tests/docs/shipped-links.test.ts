/**
 * The links in the files we PUBLISH have to work from where they are published.
 *
 * `CHANGELOG.md` ships inside the npm package (v0.25.0) because several releases
 * require an action rather than merely describing one, and `node_modules` is
 * where an agent inspecting the installed package looks. But `bugs/`, `plans/`
 * and `src/` are not in `files`, so every relative link in it — all 17 —
 * resolved to nothing from the tarball. Measured on the published 0.25.0
 * artifact, not inferred.
 *
 * Absolute GitHub links fix that and introduce the opposite hazard, which is why
 * this test exists rather than just the rewrite: the repo's link checker only
 * ever validated RELATIVE links, so a `blob/main/...` URL was checked by nothing
 * and rotted in silence. It already had — `plans/0070-a-rule-must-assert-something.md`
 * had moved to `plans/completed/` and the changelog still linked the old path, in
 * two places, shipped.
 *
 * So the property is checked from both directions: no relative link may remain
 * in a shipped file, and every absolute link into this repository must name a
 * path that exists in it.
 *
 * eess's packages left their changelogs out until
 * [bug 1166](../../../../work/bugs/fixed/1166-the-npm-packages-hold-no-changelog.md), so the first
 * row below asks every published package for its own. The changelogs are read here for all of them;
 * the other packages' READMEs are
 * [bug 0181](../../../../work/bugs/0181-link-checks-cover-one-package-of-six.md)'s.
 */
import { describe, it, expect } from 'vitest'
import fs from 'node:fs'
import path from 'node:path'

import { packageRoot, repoRoot } from '../roots.js'

const BLOB = 'https://github.com/nielspeter/eess/blob/main/'

/** Files of eess-ts's package.json `files` that can contain links. The second row derives the list. */
const SHIPPED = ['README.md', 'CHANGELOG.md']

/** What a `package.json` says of what npm packs, `undefined` where npm publishes nothing of it. */
function filesOf(dir: string): readonly string[] | undefined {
  const pkg: unknown = JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf-8'))
  if (pkg === null || typeof pkg !== 'object') return undefined
  if ('private' in pkg && pkg.private === true) return undefined
  if (!('files' in pkg) || !Array.isArray(pkg.files)) return []
  return pkg.files.filter((f: unknown): f is string => typeof f === 'string')
}

/** The folders of the packages npm publishes: every one under `packages/` that is not private. */
const PUBLISHED = fs
  .readdirSync(path.join(repoRoot, 'packages'))
  .map((name) => path.join(repoRoot, 'packages', name))
  .filter((dir) => filesOf(dir) !== undefined)

/** Each shipped file whose links are read here, named from the repository's root. */
const SHIPPED_FILES = [
  ...new Set([
    ...SHIPPED.map((name) => path.join(packageRoot, name)),
    ...PUBLISHED.map((dir) => path.join(dir, 'CHANGELOG.md')),
  ]),
].map((file) => path.relative(repoRoot, file))

/**
 * A shipped file's prose: a changelog names link syntax in code (`` `[x](./b.md#gone)` ``), and that
 * is an example, not a link. A span ends at as many backticks as it began with.
 */
const read = (name: string): string =>
  fs
    .readFileSync(path.join(repoRoot, name), 'utf-8')
    .replace(/^```[\s\S]*?^```/gm, '')
    .replace(/(?<!`)(`+)(?!`)(?:(?!\n\n)[\s\S])*?(?<!`)\1(?!`)/g, '')

describe('files that ship inside the package', () => {
  it('hold the changelog, in every package npm publishes', () => {
    // What a release asks of an adopter is written there, and `node_modules` is where an agent looks.
    const without = PUBLISHED.filter(
      (dir) =>
        !(filesOf(dir) ?? []).includes('CHANGELOG.md') ||
        !fs.existsSync(path.join(dir, 'CHANGELOG.md')),
    ).map((dir) => path.relative(repoRoot, dir))
    expect(PUBLISHED.length).toBeGreaterThan(1)
    expect(without).toEqual([])
  })

  it('are the ones this test knows about', () => {
    // Derived from package.json rather than hard-coded, so adding a shipped
    // markdown file fails here instead of silently escaping the checks below.
    const shippedMarkdown = (filesOf(packageRoot) ?? []).filter((f) => f.endsWith('.md'))
    expect([...shippedMarkdown].sort()).toEqual([...SHIPPED].sort())
  })

  for (const name of SHIPPED_FILES) {
    it(`${name} has no relative links, because the directories they point at are not published`, () => {
      const relative = [...read(name).matchAll(/\]\((\.{1,2}\/[^)#\s]*)/g)].map((m) => m[1])
      // README's links into `docs/` are the exception this asserts against:
      // `docs/` is not shipped either, so a relative link there is broken in the
      // tarball exactly as the changelog's were.
      expect(relative).toEqual([])
    })
  }
})

describe('absolute links into this repository', () => {
  // The half nothing checked. A `blob/main/...` URL is invisible to a
  // relative-link checker, so it rots the moment a file moves — and files in
  // this repo move on purpose (`bugs/X` → `bugs/fixed/X`, `plans/X` →
  // `plans/completed/X`). Validated against the working tree, which is a
  // different derivation from the URL itself.
  // Shipped files only. The `ts-archunit` original also scanned `plans/ROADMAP.md`
  // — in eess that corpus lives under `work/` and its relative links are already
  // validated by `check:corpus` (930 checks), so adding it here would be a second
  // mechanism for a fact one already covers.
  it('name paths that exist', () => {
    const broken: string[] = []
    let total = 0
    for (const name of SHIPPED_FILES) {
      for (const match of read(name).matchAll(
        new RegExp(BLOB.replaceAll(/[.*+?^${}()|[\]\\]/g, '\\$&') + '([^)\\s#]+)', 'g'),
      )) {
        total += 1
        const target = match[1]
        // The MONOREPO root: a `…/eess/blob/main/<path>` URL is repo-relative, so
        // `docs/agent-integration.md` is resolved from the repository and not from
        // this package — the same URL would 404 on GitHub if it were not.
        if (target !== undefined && !fs.existsSync(path.join(repoRoot, target))) {
          broken.push(`${name} -> ${target}`)
        }
      }
    }
    // Non-vacuity: if the regex stops matching, this test silently certifies
    // nothing.
    //
    // The floor is low, not the count of the day: a changelog only grows, and the
    // links in it are the ones a changeset happened to carry.
    expect(total).toBeGreaterThan(0)
    // Red in the pull request that moves a record: `check:corpus` mends links in its own roots, and
    // `packages/` is in none of them. The copy on npm keeps the old link until the next release.
    expect(
      broken,
      'a file that ships links a path that is not there: write the path the record moved to, in each file named',
    ).toEqual([])
  })
})
