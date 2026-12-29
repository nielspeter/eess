# Releasing

eess publishes its six packages to npm from a **version tag**, via a GitHub
Actions workflow ([`.github/workflows/publish.yml`](.github/workflows/publish.yml))
that authenticates with npm through **OIDC trusted publishing** — no `NPM_TOKEN`,
no `npm login`, no OTP in CI — and attaches **build provenance** (SLSA). The
packages are versioned with [changesets](https://github.com/changesets/changesets).

The whole loop is: describe the change → bump versions → tag → push. The tag does
the rest.

The same tag publishes the Python packages to PyPI, from the same workflow and by
the same means: see [The Python packages](#the-python-packages).

## The changeset is not optional (bug 0106)

`npm run check:release` fails any PR that changes a package without declaring a
release for it. "Changes a package" means **any file under `packages/<name>/`** —
tests and package-local docs included. That is changesets' own definition, and
sharing it is deliberate: a second, private notion of "a change that doesn't
count" would live in the tool where nobody can review it.

Three ways to satisfy it, all of them declarations:

| situation                        | declare it with                                   |
| -------------------------------- | ------------------------------------------------- |
| the change ships something       | `npm run changeset` — pick the package and a bump |
| it ships nothing a consumer sees | `'@nielspeter/eess-<x>': none` in a changeset     |
| nothing in the PR ships, at all  | `npx changeset add --empty`                       |

`none` is a real changesets bump type: recorded, no version change. Prefer it
over `--empty` in a mixed PR — `--empty` waives the whole run, and the gate says
which packages it therefore left unchecked.

## A migration names its import line (bug 0273)

If a changeset tells an adopter to call something different, **put the import
line in the fence.** `check:docs-code` compiles the import statements of every
`ts` fence under `.changeset/`, so the specifier and every named member are
resolved against the built packages.

**What is gated and what is not.** Nothing checks that you wrote an import line.
A migration written purely in prose, or with a fence that has no import, passes
free — it is a fragment, and no mechanism reads English. What is gated is that
the line you DID write resolves. So this section is a convention held by review,
not by the build, and the build's job is to make the convention worth following:
the moment you state where a symbol lives, that statement becomes falsifiable.

```ts
import { finishPreset } from '@nielspeter/eess-ts'

finishPreset(violations, { report: 'throw' })
```

The reason is a defect that shipped to a release-ready PR. Plan 0263 Phase 5
wrote, in prose, that the replacement symbol "is exported from the same three
places the alias was". It was not — the `/presets` subpath did not carry it, and
an adopter following the migration verbatim would have got a link-time error.
Three reviewers found it and no gate could, because **a claim about where a
symbol lives is not checkable until it is written as an import.** Writing the
import line is what converts the claim from prose into something that fails the
build.

Only the import lines are compiled, not the whole snippet. A migration reads
`finishPreset(violations, …)` where `violations` is the reader's variable, and
demanding a runnable example would push authors toward ceremony or toward the
skip directive — a gate people route around is worth less than none (ADR-009
rule 1). A fence with no import claims nothing checkable and is counted as a
fragment, which is also what makes the "before" half of a migration free: a bare
`throwIfViolations(violations)` asserts nothing about where anything is exported.

**Two things the gate does about being routed around.** A changeset fence that
carries an import but is not tagged `ts`/`typescript` is counted and named in the
summary — the three-character retag that would silence it leaves a trace, the way
the skip directive does. And a failure in a changeset prints a remedy saying the
import line is a claim about where a symbol is exported, rather than offering the
skip directive as an equal option.

**Running it.** `check:docs-code` is late in `npm run validate` and is not in
`check:fast`, because it needs a built `dist`. Once built, run it directly —
`npm run check:docs-code`, about a second — rather than waiting for the full
chain or for CI.

**A rename in a later PR can red a changeset that PR did not touch.** Pending
changesets are checked on every run, so renaming or moving a symbol reds any
pending migration naming it, and the author of the rename has to edit someone
else's unreleased document or mark it skipped. That is the intended behaviour —
shipping a dead migration is the thing being prevented — but it is a real cost
while a release train is long, and it is better met knowingly than as a surprise.

**Showing a "before" that no longer resolves.** If the before-side genuinely
needs its old import line, put `<!-- eess-docs-code-skip: pre-migration example -->`
immediately above the fence. The gate counts skipped fences in its summary, so
this is visible rather than silent. Note that `changeset version` copies the body
verbatim, comment included — it will not render, but it does reach the published
`CHANGELOG.md`.

## A release with several breaks gets a migration page

`changeset version` writes each package's changelog in changeset order, so a
train carrying many breaks scatters them through a long list an adopter has to
reassemble. The v0.5 train carries thirty changesets with eleven breaks in them,
and one of those breaks lands deep in a changelog of nearly a thousand lines. No gate can fix that, and
nothing in this file used to ask anyone to.

So: **when a release carries three or more breaking changesets, write a migration
page before cutting it.**

**Nothing checks this, and that is a choice rather than an oversight.** The
breaking count is machine-readable — `check:release` already reports it — so
"a train with three or more marked breaks has a `docs/migrating-*.md`" is a
Tier-1 check somebody could write. What it cannot check is whether the page is
COMPLETE: a twelfth break lands, the page stops covering the release, and the
gate stays green while saying the obligation is met. A mechanism that fires on
the presence of a file and calls that compliance is the shape ADR-009 warns
about, so this stays a convention held by review until someone has a better
answer than file-exists. Treat the rule as binding on you, not on the build. [`docs/migrating-to-0.5.md`](./docs/migrating-to-0.5.md)
is the worked example.

**Where it goes**, so the next one does not re-litigate this:

- The file is `docs/migrating-to-<kernel version>.md`. Only the `migrating-*`
  prefix is load-bearing — `check:docs-code` reads any `docs/migrating-*.md` as
  import claims by pattern, so that is what gets its import lines compiled. The
  rest of the name is for readers.

  **Whenever the tag is not the kernel's version, name the page after the TAG**
  (`migrating-to-0.9.md`, `-0.13.md`, `-0.14.md`). The kernel reached 0.6.0 on the train tagged `v0.9.0`, because
  `v0.6.0` had already been cut for an eess-ts-only release. Naming that page
  `migrating-to-0.6.md` would have put it beside `migrating-to-eess-ts-0.6.md`
  meaning something else, and an adopter arrives from the GitHub Release holding
  the tag, not the kernel's version. So: `migrating-to-0.9.md`, with the kernel's
  real version in the page's own version table. Written down because the rule
  above does not cover the collision and the next person would re-decide it.

- A **"Releases & migration"** group in `docs/.vitepress/config.ts`, newest first.
  Not "Introduction": that is what a new reader walks top to bottom, and a
  migration page is useless to someone installing fresh.
- A **banner above `## Packages`** in `README.md`. **One at a time** — the next
  release carrying breaks replaces it, it does not stack.
- The **GitHub Release**, which needs a manual step; see the release sequence.

What made the worked example worth writing:

- It is ordered by **what the reader has to do**, not by package or by changeset.
- It separates changes needing a code edit from ones where a passing build simply
  goes red — that second group is invisible in a changelog and is what actually
  surprises people.
- Its fences are checked, and you do not have to wire that up: any
  `docs/migrating-*.md` is read as import claims by pattern, so its import lines
  compile against the built packages. Name the file that way and it is covered.

**The cost, which is bounded but not zero.** A migration page pins the build to
whatever it imports, forever, and a page naming `/internal` symbols pins the
build to internal stability — which inverts what that entry point is for. A
changeset has the same cost and escapes it because `changeset version` deletes
it. A page does not. So when the release after next makes a page historical,
either drop the import fences to prose or rename it out of the pattern. Do not
leave a frozen document holding the engine still.

## Signalling a breaking change (bug 0184)

A break must be **marked in the body** and bumped `major`. `check:release`
reads the marker, not your prose.

| what you write                                        | also accepted                                                   |
| ----------------------------------------------------- | --------------------------------------------------------------- |
| a line starting `**Breaking …**` — the house spelling | `__Breaking …__`, and behind a list marker (`- **Breaking …**`) |
| a `## Breaking` heading                               | any heading level, `#` to `######`                              |
| `BREAKING CHANGE:` at the start of a line             | `BREAKING-CHANGE:`, and the plural `BREAKING CHANGES:`          |

This table states no count on purpose. Its first version said "4 of the pending
changesets use it" and was wrong one commit later; `check:release` prints the live
number on every run, which is the copy that cannot drift.

**Two spellings that DO fire and should not**, accepted deliberately:
`**Breaking changes:** none` and `**Breaking change avoided**`. The gate reads the
marker, not the sentence after it. Detecting those needs a negation test inside
the bolded span, and `**Breaking:** none of the old exports remain` contains
"none" while being a real break — so that would trade a loud false positive for a
silent false negative on a path that cannot be undone. Write a bolded `**Breaking
…**` lead only when something actually broke; if you hit this, the remedy the gate
prints (delete the marker) is the right one.

**From 1.0 a break is a `major`**, never `minor` and never `patch`: both are
releases an adopter's `^1.0.0` takes without reading anything. `check:release`
fails a marked break whose owner is not `major` (`release/breaking-needs-major`).

**A fix that makes a wrongly green run red is not a break** (decided 2026-12-28
under the owner's delegation). It is a `patch` or a `minor`, it is not marked
breaking, and its changeset names it in the adopter's words: "A check that was
green can turn red", with who is affected.

**An accepted finding that a baseline reports once more, because the engine now
knows it by another identity, is not a break either** (decided 2026-12-29 under
the owner's delegation; 1.0.3 shipped one as a patch). It is a `patch`: it fails
closed, hides nothing, and writing the baseline again clears it. Its changeset
says whose entries, and to look at what is reported before writing it again.

**A fix by which a finding goes quiet is at least a `minor`** (decided 2026-12-29,
with bug 1126), and its changeset says so in its first lines, before anything
else: which files, imports or calls are judged no longer, and how an adopter
finds theirs. A run that turns red is seen; one that says less is not.

Before 1.0 the rule was the other way round: on a `0.x` package a break was a
`minor`, because `^0.x` ranges do not take a minor and `major` would have taken
the package to `1.0.0`, a permanent stability claim. The native release made that
claim on purpose (the next section, "The 1.0 release"), so the `0.x` rule no
longer applies to any package of the family.

**Name the owning package when the changeset touches several.**
`**Breaking (@nielspeter/eess-ts):**` makes ownership machine-readable, and the
rule then requires _that_ package at `major`.

Without an owner it can only ask that **at least one** package is `major`,
because a break is owned by one package while its siblings take a dependency
patch — `assertion-less-rules-fail.md` was kernel `minor` plus five dialects on
`patch`, and demanding all of them would redden a correct changeset.

That weaker form has a real hole, and the gate says so out loud rather than
hiding it: kernel `major` with the break actually in a dialect on `patch` passes.
A green run prints how many changesets were checked loosely for exactly this
reason. If your changeset names more than one package, name the owner.

**A break in the kernel must name the dialects, at `major`.** `@nielspeter/eess`
is a regular dependency of all five dialects. An adopter installs `eess-ts`, holds
no range on the kernel at all, and an undeclared dialect inherits the kernel's
release as a **patch** — a version their `^1.0.0` takes without asking, under a
changelog reading only "Updated dependencies" (bug 0185).

**There is no configuration that changes this.** `updateInternalDependencies` is
not it: changesets hard-codes the inherited type to `patch` in
`assemble-release-plan`, and reads that setting only in `apply-release-plan`, as
the threshold for rewriting the dependency RANGE string. Declaring the dialect is
the only lever.

Declaring each dialect at `major` in the same changeset does both things: the
dialect ships on a version an adopter will not silently take, and the changeset's
TEXT lands in that dialect's own changelog instead of "Updated dependencies".
`release/break-names-dependents` enforces it.

`patch` is not enough and the gate says so. Measured on this repo's own model
changeset, on `0.x`: with the dialects at `patch`, `eess-ts` released as `0.3.1`
and the rendered entry read `**Breaking:** …` under a heading that said
`### Patch Changes`; at `minor` it released as `0.4.0` with the text under
`### Minor Changes`. From 1.0 a `minor` is what `^1.0.0` takes, so the dialects
are named at `major`, and the text lands under `### Major Changes`.

Peer dependents are NOT required — but not for the reason first written here.
Declaring a peer dependent does **not** trigger the `1.0.0` escalation: measured,
that setting governs automatic bumping of an _undeclared_ peer dependent, and an
explicit declaration is honoured unchanged. The argument that survives is weaker:
a peer is a range the consumer resolves. `onlyUpdatePeerDependentsWhenOutOfRange`
leaves crossvalidate unbumped on purpose — that is the countermeasure for the
`1.0.0` escalation. The cost is that crossvalidate's changelog cannot record a
sibling break.

**Keep the floors at the shipped versions.** They were `>=0.1.1` until 2026-08-24,
which admitted any dialect ever published. That was harmless only while every
package sat on the same kernel range; the kernel split (ADR-011) ended that, and
a consumer on the newest crossvalidate plus a floor-old dialect would have
resolved **two copies of `@nielspeter/eess`** — which holds module-level mutable
state (edge-coverage counters, comment-suppression counters, identity
collisions, the cache registry), so the state silently splits. Raise each floor
to the version this release ships. A `>=X` range never goes out of range upward,
so doing so cannot trigger the escalation.

**Do it in the `changeset version` commit, not before it.** `npm run
version-packages` does: `scripts/raise-peer-floors.mjs` runs after `changeset
version` (step 3a). Raising a floor to a version that is not published yet makes
`npm install` fail with `ETARGET` for every fresh clone — and CI does not notice,
because `npm ci` builds from `package-lock.json` and npm's lockfile validation
compares names and versions only, never `peerDependencies`. Green build, broken
clone. Measured on this repo when the floors were raised one commit early, and
again on the 1.0 branch (`npm install` refused `@nielspeter/eess-gherkin@>=1.0.0`).

**The limit, stated because it is load-bearing:** an unmarked break is not
caught. This gate exists to stop a changeset that SAYS "Breaking" from shipping
as a patch — it does not infer intent from prose, and no gate does. If you are
breaking something, write the marker.

`none` is not a way out. It means "no release, recorded", and a body declaring a
break alongside it is still wrong; the rule fires and says so.

The gate reads a **base ref** (`EESS_RELEASE_BASE`, else the PR's target, else
`origin/main`, else `main`) and hard-errors if none resolves, so CI checks out
with `fetch-depth: 0`. It runs on pull requests only: after a merge there is no
diff left to read.

**On a release commit it stays green by design.** `changeset version` deletes the
changesets it applies, so step 4 below looks like "packages bumped, nothing
pending". The gate reads the consumed files back out of the base ref and credits
them — but it still fails if `changeset version` bumped a package no changeset
named.

## The 1.0 release

The release that moves eess onto its native engine is **1.0.0 for all six
packages**, released together: ADR-025 clause 10's one major version of every
package. It is the family's stability claim, and from it the rule above holds:
every breaking change is a major version.

- **Every changeset of the release declares `major`** for each package it names
  (`none` stays `none`), so `changeset version` takes each package from its `0.x`
  version to `1.0.0`. A changeset that breaks nothing is `major` too: it ships in
  the same release, and its entry sits under `### Major Changes` with the rest.
- **The tag is `v1.0.0`**: the kernel's version, and above the last tag, `v0.22.0`.
- **One migration page**, [Migrating to 1.0](./docs/migrating-to-1.0.md): what the
  native engine means for an adopter, every breaking change with what it prints
  and its before and after, and every changeset of the release.
- **Steps 3a and 3b as for any release**: eess-crossvalidate's peer floors go to
  `>=1.0.0`, and the README Packages table reads `1.0.x` for each package.
- **`@nielspeter/eess-binding`**, the package of the native library
  (`packages/binding`, built from `native/`), versions through changesets like
  the six: its changeset is `major`, so it goes from `0.1.0` to `1.0.0` with
  them. The kernel pins it exactly (the plan format is between them), and
  `changeset version` moves the pin with it. The library reports the
  package's version: `npm run build:native` builds it with that version, so
  the release's library says `1.0.0`. A change under `native/crates`,
  `native/vendor` or the workspace's Cargo files is a change to this package
  for `check:release`.

## Release steps

From a clean `main`:

```bash
# 1. Describe what changed (interactive: pick packages, bump type, write a summary)
npm run changeset

# 2. Apply the bumps — updates package.json versions, writes per-package
#    CHANGELOG.md, and bumps internal dependency ranges; then raises
#    eess-crossvalidate's peer floors (step 3a) and writes the README
#    Packages table's Status cells (step 3b)
npm run version-packages

# 3. Sync the lockfile — changeset does NOT touch package-lock.json, and a stale
#    lock breaks `npm ci` in CI (see Gotchas). This step is mandatory.
npm install

# 3a. eess-crossvalidate's peerDependencies floors are the versions this
#     release ships: step 2 raised them (scripts/raise-peer-floors.mjs) and
#     printed each one it moved. `changeset version` does NOT touch them, so they
#     sat at the PREVIOUS release's numbers and admitted a dialect built against
#     the previous kernel — two kernels in one tree, with the counters and
#     registries inside them split. Measured on the 0.5 train, where the kernel's
#     surface actually differed between the two. Done by hand, the step was
#     skipped and the sequence produced the wrong artifact, so step 2 runs it.
git diff packages/crossvalidate/package.json

# 3b. The README Packages table's Status cells say each package's new
#     major.minor: step 2 wrote them (scripts/write-readme-status.mjs) and printed
#     each one it changed; a patch release keeps its cell. `check:spec` gates them
#     against the real versions, so a cell left behind reds step 4 — six
#     violations on the 0.5 train, seven on the 1.0 branch, where the step was
#     skipped. A cell it cannot read as `<major>.<minor>.x` stops step 2 by name.
git diff README.md

# 3c. Diff the about-to-ship surface against what is on npm — EVERY subpath, every
#     package — and require a changeset to name every removal. Nothing in the repo
#     catches one: the census under packages/ts/tests/matrix/ imports the LOCAL
#     dist, so both sides of it move in the same commit. See "A removal from a
#     published barrel is invisible to every gate" below for the recipe.
npm run build

# 4. Sanity-check locally
npm run validate

# 5. Commit everything the bump touched (package.json, CHANGELOGs, package-lock.json)
git commit -am "release: v0.1.2"

# 6. Push main, then push the tag (see Gotchas — the tag needs its own push)
git tag v0.1.2
git push origin main
git push origin v0.1.2
```

**The tag is normally the KERNEL's version**; the exceptions follow. The six packages do not share a number —
this release ships `@nielspeter/eess` at 0.5.0 and `@nielspeter/eess-md` at
0.6.0 — and `publish.yml` fires on any `v*`, so nothing decides this for you. The
"Versioning" section below still says the family stays "in lockstep at a common
version"; that has been false since `v0.4.0`, which was cut while md was at
0.5.0.

**When the kernel does not move, the tag takes the version of the package that does.** The kernel's
version is already tagged then, so `v0.6.0` was cut for a release that moved eess-ts alone, and its
migration page is `docs/migrating-to-eess-ts-0.6.md`. The cost: when the kernel next reaches a version
already tagged, its release takes the next free tag.

**And when the kernel's version is free but sorts below the last tag, take the next tag above it.**
Kernel 0.7.1 shipped on `v0.14.0`, not `v0.7.1`: `v0.7.0` was a dialect release with kernel 0.5.1,
so `v0.7.1` would have read as its patch, sat beside an unrelated "Migrating to 0.7" page, and sorted
below `v0.13.0` for anything that orders tags by version.
Tags only go up. The kernel's real version goes in the migration page's version table. Written down
because the rule above does not cover this case and the next release would re-decide it.

**A release carrying a migration page needs a step nothing automates.**
`publish.yml` creates the GitHub Release with `generate_release_notes: true` and
no body, so the notes are machine-made from PR titles and no authoring moment
exists. After the tag push, edit the Release to link the migration page —
`gh release edit <the release's tag> --notes-file …` — or the page you wrote is
reachable only by someone already browsing the docs.

## A removal from a published barrel is invisible to every gate (bug 0279)

**Three releases in a row have shipped a barrel removal that broke an adopter,
and each was found by the adopter.** Pre-`0.4.0` dropped exports and `0.4.0` put
twenty back after an adopter diffed every subpath; `0.5.0` dropped fifty-four
from `eess-ts`, eight of them names `0.4.0` had just restored, and two of those
stopped a consumer's rule file from loading at all (bug 0278). The sequence grew
steps 3a and 3b when other incidents showed it producing the wrong artifact. It
had no step for this one.

**The census cannot stand in for it.** `loadPublishedExports()` in
`packages/ts/tests/matrix/enumerate.ts:94` resolves the package by
self-reference, which is deliberate — it exercises the real exports map — but it
reads the LOCAL build. Delete an export and its classification row in one commit
and the matrix passes at its new, smaller size. That is exactly what `0.5.0` did.

**Root-only is not enough either.** The `0.4.0` restore included two names from
the `/presets` subpath, and `eess-ts` publishes thirteen subpaths,
`eess-crossvalidate` seven. Measured on this train: the root diff misses
`throwIfViolations` leaving `./presets`.

Run this after the build in step 3c, per package:

```bash
pkg=ts                                                   # repeat for each package
name=$(node -p "require('./packages/$pkg/package.json').name")
ref=$(mktemp -d)
# Install the PEERS too. `eess-crossvalidate`'s entries import the dialects, so
# without them every subpath imports as empty and the diff reads `published 0`
# for a surface that is fine — measured on the 0.5.1 train, five subpaths.
(cd "$ref" && npm init -y >/dev/null && npm i --silent "$name@latest" \
  @nielspeter/eess-ts@latest @nielspeter/eess-mermaid@latest \
  @nielspeter/eess-md@latest @nielspeter/eess-gherkin@latest)
keys='m=>console.log(Object.keys(m).join("\n"))'
for sub in $(node -p "Object.keys(require('./packages/$pkg/package.json').exports).join(' ')"); do
  spec="$name${sub#.}"
  (cd "$ref" && node -e "import('$spec').then($keys,()=>{})") > "$ref/old.txt" 2>/dev/null
  node -e "import('$spec').then($keys,()=>{})" > "$ref/new.txt" 2>/dev/null
  gone=$(grep -Fxv -f "$ref/new.txt" "$ref/old.txt" | tr '\n' ' ')
  printf '%-22s published %3d → local %3d  removed: %s\n' "$sub" \
    "$(wc -l < "$ref/old.txt")" "$(wc -l < "$ref/new.txt")" "${gone:-none}"
done
rm -rf "$ref"
```

**Read the denominators, not just the removals.** The loop prints a published and
a local count for every subpath precisely so that "nothing removed" cannot be
confused with a failed reference install or a stale `dist` — the same reason
every `check:*` gate in this repo prints what it scanned. A subpath reading
`published 0` means the install or the specifier is wrong, not that the surface
is clean. Verified both ways on this train: against `0.4.0` it names the root
removals **and** `throwIfViolations` leaving `./presets`, which a root-only diff
does not see; against `0.5.0` it reports `none` on all thirteen subpaths.

**It covers values only.** The loop reads runtime namespaces, so a type-only
export leaves no binding for it to miss. Measured on the `eess-ts` barrel: **88**
type-only exported names, across 50 `export type` lines, and neither this nor the
published-surface census can see one leave — a removal there breaks an adopter at type-check instead of at
load, which is quieter, not harmless. `scripts/lib/tsconfig-surface.test.mjs`
shows the shape of the answer: read the barrel's own source with ts-morph.

**`grep -Fxv -f`, not `comm -23`.** `comm` compares adjacent lines by the shell's
locale collation; these lists are in codepoint order. Measured on the `0.4.0` →
`0.5.0` root barrel under `en_US.UTF-8`, the `comm` form reports 282 removals
instead of 54 — exit 0, no warning, 228 names that never left. The migration page
shipped that mistake to adopters first.

Every name this prints must be named in a changeset, in the changeset **body**,
under a `**Breaking …**` marker. Automating the step is bug 0279.

## If a published version is broken

npm does not allow re-publishing a version, and `publish.yml` attaches
provenance, so a bad release is permanent. Two things then have to happen, in
this order:

1. **Ship the fix as a new version.** A restored export is a `patch` —
   both versions live under the same `^0.5.0` range, so the range cannot tell
   them apart, and patch is the bump an adopter takes without reading anything.
2. **Deprecate the broken version**, so `npm install` says so at install time
   rather than leaving every fresh install on the broken one:

   ```bash
   npm deprecate '@nielspeter/eess-ts@0.5.0' 'Broken barrel: isStrictFamily/resolveFlag missing — a rule file importing either fails at ESM load. Use 0.5.1.'
   ```

   Deprecate the exact version, never a range that would catch the fix. This is
   a manual step; nothing in `publish.yml` does it.

3. **Do not undo step 3a because the fix touched one package.** The peer floors
   in `eess-crossvalidate` are what stop a broken version resolving beside its
   siblings, and after a fix release they still admit the broken one — a
   `>=0.5.0` floor keeps accepting `0.5.0` once `0.5.1` exists. Step 2 raises
   the floor to the version that carries the fix; to keep one lower, decide out
   loud that it does not matter for this one and say why in the changeset.

Do not reach for `npm unpublish`. Inside 72 hours it succeeds and breaks every
tree that already installed the version. Past 72 hours npm allows it only under
narrow conditions, and a package with dependents is not one of them. Deprecation
is the tool that exists for this; unpublishing is not a rollback.

That's it. The tag push triggers `publish.yml`, which:

1. installs, builds (dependency-ordered), and runs the release gates —
   `typecheck` · `lint` · `format:check` · `test`;
2. publishes every package **not already on npm** at its current version, in
   dependency order (kernel → dialects → crossvalidate), with `--provenance`;
3. creates a GitHub Release from the tag.

Watch it: `gh run watch $(gh run list --workflow=publish.yml --limit 1 --json databaseId -q '.[0].databaseId')`.

The publish step is **idempotent** — it skips any `name@version` already on the
registry, so a re-run after a partial failure is safe, and re-tagging is fine.

## The Python packages

Seven projects go to PyPI ([plan 0686](./work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md),
[ADR-027](./adr/027-every-host-language-writes-every-dialect.md)): `eess-binding` (the engine: one wheel
with a library for each claimed platform, and one without, which refuses to judge, for every other),
`eess` (the kernel), and the dialects `eess-md`, `eess-gherkin`, `eess-mermaid`, `eess-py` and
`eess-crossvalidate`. A Python project installs a dialect and needs no Node.

**One version in both registries.** A Python distribution has the version of the npm package it
belongs to, and asks for the others by the ranges that package asks for them by: `eess` pins
`eess-binding` exactly, and a dialect takes a range of `eess` and names no engine.

| on PyPI              | its version is the one in             | its manifest                                                 |
| -------------------- | ------------------------------------- | ------------------------------------------------------------ |
| `eess-binding`       | `packages/binding/package.json`       | `native/crates/eess-seam-python/pyproject.toml`, `fallback/` |
| `eess`               | `packages/core/package.json`          | `packages/core/python/pyproject.toml`                        |
| `eess-md`            | `packages/md/package.json`            | `packages/md/python/pyproject.toml`                          |
| `eess-gherkin`       | `packages/gherkin/package.json`       | `packages/gherkin/python/pyproject.toml`                     |
| `eess-mermaid`       | `packages/mermaid/package.json`       | `packages/mermaid/python/pyproject.toml`                     |
| `eess-crossvalidate` | `packages/crossvalidate/package.json` | `packages/crossvalidate/python/pyproject.toml`               |
| `eess-py`            | `packages/py/package.json`            | `packages/py/pyproject.toml`                                 |

`eess-py` has no npm package, so `packages/py/package.json` is a private manifest that carries a name,
a version and its range of the kernel, and nothing else. With it the release tools need no second
path: `check:release` asks a changeset for a change under `packages/py/`, `changeset version` bumps
it and writes its changelog (`privatePackages` in `.changeset/config.json`: versioned, never tagged
or published to npm), and `publish.yml`'s npm loop names its packages, so it never sees this one.

**Nothing is added to the release steps.** Step 2 (`npm run version-packages`) ends with
`scripts/write-python-versions.mjs`, which writes each `pyproject.toml`'s version and ranges from the
`package.json`s and prints each value it moved; commit them with the bump. A manifest that says
otherwise is refused three times, each before anything is uploaded:

- `npm run check:release` (`scripts/lib/python-versions.test.mjs`) fails on a `pyproject.toml` that
  does not say its `package.json`'s version or ranges, and `publish-pypi` runs that test again;
- `wheels.py`, which builds every wheel, refuses to build one whose manifest says another version
  than its `package.json`, or asks for a version of a package that the build does not make;
- `publish-pypi` runs `wheels.py --release` on the files it is about to upload: the folder must hold,
  and hold only, the binding's wheel for each platform `packages/binding/package.json` claims, the
  fallback, and one wheel of each of the other six, each named, stamped and asking for the others as
  its manifest says, none stamped as a preview, and none without the page PyPI shows of it or with
  a page that says it is not on PyPI (a version's page cannot be edited once it is up).

**What the tag does.** `native-platforms` builds the wheels in the jobs that build the Node library
(`preview: false`: a pull request's wheels carry their commit in the version, which PyPI refuses), and
checks them on a clean runner of each platform at Python 3.12 and 3.15: installed from the files
alone, a rule file judged, the fallback's refusal read. `publish-pypi` waits on all of it, in the
environment `release`, beside `publish`: **two jobs wait for the release's "go"** (whether GitHub
asks once for both or once for each is seen at the first release). It attests
every wheel and uploads all of them in one call, by trusted publishing (no token) with PyPI's own
attestations. PyPI checks no dependency at an upload; the files go up by name, `eess` before
`eess-binding` before the dialects, so for the seconds between two files `pip install eess` finds
no `eess-binding` of the version it pins and says so, or keeps the release before. PyPI serves no
wheel to a runner the release does not build for (Windows, macOS on Intel, musl) other than the
fallback, which installs and refuses.

**A job that stopped is run again with "Re-run failed jobs", never "Re-run all jobs".** A version
PyPI already has is skipped, as the npm loop skips one, so the second run uploads what is missing.
"Re-run failed jobs" takes the artifacts the first run built; "Re-run all jobs" builds the wheels
again, the same names with other bytes, of which PyPI keeps the first without a word while GitHub
attests the second.

**A red Python job on the tag holds npm too.** `publish` waits on all of `native-platforms`, and the
wheels, their smoke and eess-py's tests on macOS and linux-arm64 are jobs of it. A failure there that
is not the release's own (the index while a wheel is built, a runner without Python 3.15) delays an
npm release that is otherwise ready: re-run the failed job. So that the tag is not the first time
the release's stamps are built on linux-arm64 and macOS (a pull request always builds previews),
start `native-platforms` by hand on the commit to be released, with `preview` unticked, before
tagging it: `gh workflow run native-platforms.yml --ref <branch> -f preview=false`.

**After the first release, `none` for a Python package means its change is not shipped.** A change
under `packages/<name>/python` or `packages/py` whose changeset says `none` builds a wheel of a
version PyPI has, and the upload passes over it without a word, as the npm loop does.

**Owed, the owner's to decide before the first break in a Python builder:** a distribution has one
version in both registries, and from 1.0 every break is a major. A break in `eess-md`'s Python
builder alone would then take `@nielspeter/eess-md` to 2.0.0 on npm with nothing broken for
TypeScript. The pages say "in the making: what a rule says may still change", which is a promise the
version rule does not make.

**An engine fix that a dialect's rules need names that dialect in its changeset too.** A release that
bumps the engine and the kernel and no dialect reaches a project that runs `uv pip install -U
eess-py`, and does not reach one that runs `pip install -U eess-py`: pip upgrades the package it is
named and leaves a dependency that still satisfies its range (measured with pip 26.2.1 and uv 0.13.1,
[plan 0686](./work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 82). The
packages' pages say `pip install -U eess-py eess`; a changeset that names the dialect makes the plain
command enough.

**If a published version is broken**, PyPI's word for npm's `deprecate` is _yank_ (the project's
page on pypi.org → Manage → Releases → Options → Yank, by hand, with a reason): installers skip a
yanked version unless a project pins it exactly. A version number is never free again on PyPI
either, so the fix is the next patch.

### One-time setup on pypi.org (owed for all seven, one at a time)

Unlike npm, PyPI needs no first publish by hand: a **pending publisher** stands for a project that
does not exist yet, and the workflow makes the project. So no placeholder version is published, and
every version on PyPI comes from the workflow with its attestations. A pending publisher does
**not** reserve the name: until its project is made, anyone may still take it.

On pypi.org, with two-factor authentication on: **Account settings → Publishing → Add a new pending
publisher → GitHub**:

- **PyPI Project Name:** one of `eess`, `eess-binding`, `eess-crossvalidate`, `eess-gherkin`,
  `eess-md`, `eess-mermaid`, `eess-py`
- **Owner:** `nielspeter`
- **Repository name:** `eess`
- **Workflow name:** `publish.yml`
- **Environment name:** `release` (see "One environment or two" below, before the first is added)

**Fill in Environment name every time: the form lets it be empty, and an empty one stops the upload
halfway** ([bug 1066](./work/bugs/fixed/1066-a-pending-publisher-without-its-environment-stops-the-upload-halfway.md)).
A publisher added without it is stored as "Environment name: (Any)", which is another publisher than
the one that names the environment. Nothing says so before the upload: the job's exchange is accepted
(an "(Any)" publisher matches the job's identity), the project is made, and "Every project of the
release exists" passes. The upload's token is then made from one publisher, the one that names the
environment, and is good only for the projects that have that one: the upload stops at the first
project that has not, with "403 Invalid API Token: OIDC scoped token is not valid for project
'<name>'", after the projects before it have gone up. **So "nothing is uploaded until all seven
exist" does not cover this: a release can stop half uploaded**, and stays so until it is mended.

- **To see it**, before the round that uploads: each project's page, `…/manage/project/<name>/settings/publishing/`,
  lists its publisher, and none may say "Environment name: (Any)". A pending one is listed with its
  environment under Account settings → Publishing.
- **To mend it:** on that project's page, **Add a new publisher** with the four values above, the
  environment named. Then **Re-run failed jobs**: what was uploaded is skipped, the rest goes up.

**PyPI holds one pending publisher for one configuration** (owner, repository, workflow and
environment), and the seven projects share one: the form refuses a second while one is pending, with
"A pending trusted publisher matching this configuration has already been registered for a different
project name" (met on test.pypi.org at the first rehearsal, 2026-12-27,
[bug 1065](./work/bugs/fixed/1065-the-first-pypi-release-counted-on-three-pending-publishers-and-an-answer-a-minute-old.md)).
An account may hold three pending publishers (PyPI's `warehouse/accounts/views.py`: "You can't
register more than 3 pending trusted publishers at once"), but of three configurations, so that
limit is never the one met here. And PyPI makes **one** project from its pending publisher when the
workflow exchanges its identity for an upload token, a token that is for the projects made by then
(`native/ci/pypi_projects.py` cites the source). So the seven projects are made in seven rounds, on
the first release's tag, one in each run of `publish-pypi`, which uploads nothing until all seven
are there:

1. Before the tag: add one pending publisher (the job names `eess` first; any of the seven will do).
2. Push the tag and approve. `publish-pypi` makes that project and **stops, by design**, at "Every
   project of the release exists on PyPI". Its last line names the one project to add a pending
   publisher for next, with the five values of the form.
3. Add that one. On the run's page: **Re-run failed jobs**, and approve. It makes that project and
   stops again, naming the next. Five times more, the same.
4. Add the seventh. Before approving this round, look at **Your projects** on pypi.org: all seven are
   there after it, and the six already made are there now. A name that someone else took in the
   meantime answers the job as a project of ours does, and its upload would be refused halfway.
   **Re-run failed jobs**, approve: the seventh is made and everything is uploaded.

A round takes the job a minute or two, and up to three where nothing was pending: PyPI's cache
answers "not there" for a minute after it was asked about a name it did not have, also about a
project made since, so after its exchange the job asks again every ten seconds, for three minutes at
most, until the project shows. A run started with no publisher added changes nothing and names the
same project again.

npm has gone out at step 2 already (`publish` does not wait for PyPI), so between steps 2 and 4 the
release is on npm and not on PyPI. From the second release on, every project exists, nothing is
exchanged there, and one approval uploads.

**One environment or two.** Both publish jobs wait in `release`. If GitHub asks once for both, npm
cannot be let go while PyPI is held, which is what the first release's rounds want. An environment of
its own for PyPI (`release-pypi`: the same reviewer, the same `v*` tag rule, and `environment:` of
`publish-pypi` changed to it) gives that. The environment's name is part of every pending publisher,
so it is chosen **before** the first is added: changing it later is seven publishers edited by hand.
The workflow says `release` until the owner says otherwise.

**The rehearsal, on TestPyPI (optional, and the only proof before the release).** None of the above
has run against PyPI: the exchange is tested against a stand-in (`native/ci/test_pypi_projects.py`).
`.github/workflows/publish-testpypi.yml` runs the same steps against test.pypi.org, which has pending
publishers and the same limit of one for a configuration, from a commit and not a tag, with nothing of
npm's:

1. An account on test.pypi.org (it is another index: another account, another two-factor setup).
2. There, one pending publisher as above, with **Workflow name** `publish-testpypi.yml` and
   **Environment name** `testpypi`, filled in every time as above.
3. `gh workflow run publish-testpypi.yml --ref <the branch to be released>`, then the rounds as
   above, each after the first by **Re-run failed jobs**.

It builds the wheels as a release does, so it also proves the release's stamps on every platform.
GitHub starts a workflow by hand only once its file is on `main`, so the rehearsal's place is after
the branch that brings it has merged and before the tag. `native-platforms.yml` is on `main` already
(without its manual start), so `--ref` of a branch that has it may start it before the merge: not
tried, and one command tells.

**It proves once for each version.** A version uploaded there is spent there and nowhere else, and a
second rehearsal of the same versions finds every project and every file, exchanges nothing, skips
every upload and is green, having proved nothing. It does not show whether GitHub asks once or twice
for `release` (it has one job, in `testpypi`, an environment GitHub makes at the first run, with no
reviewer). And TestPyPI's names are not PyPI's: one of the seven may be taken there, which its form
says when the publisher is added, and which says nothing about the release.

**What the rehearsal of 2026-12-28 proved** (run 52202388421, on `main` at 1b63a4c5): the six projects
TestPyPI lacked were made one in each round, each stop naming the next; all ten wheels were uploaded
by trusted publishing with the index's attestations; and `eess-py==1.0.0`, installed from
test.pypi.org into a clean environment, brought `eess` and `eess-binding` 1.0.5 and judged a rule
written in Python, red with a violation and green without. It also met the empty Environment name
above: five of the seven publishers had been added without it, and the upload stopped at
`eess-crossvalidate` after two projects, until a publisher that names the environment was added on
each of the five projects' pages. **What it does not prove:** anything about pypi.org, where every
publisher is added anew (TestPyPI is another index with another account); the environment `release`,
its reviewer and GitHub's question for two jobs (it ran in `testpypi`, which has no reviewer); the
build-provenance attestation, which only `publish-pypi` makes; and npm's half.

Until the account and its publishers exist the workflow does nothing: it is started by hand only, and
without a publisher it stops before any upload, naming the publisher to add.

## Gotchas (learned the hard way)

- **Commit the lockfile.** `changeset version` bumps `package.json` but not
  `package-lock.json`. If you commit the mismatch, CI's `npm ci` sets up the
  workspace in a degraded state and the build/bins break. Always run
  `npm install` after `version-packages` and commit the updated lock.
- **Lightweight tags need their own push.** `git push --follow-tags` only pushes
  _annotated_ tags. `git tag vX.Y.Z` makes a lightweight tag, so push it
  explicitly: `git push origin vX.Y.Z`. Without it, the workflow never fires.
- **The build is dependency-ordered on purpose.** The root `build` script builds
  the kernel, then the dialects, then `crossvalidate` — because `crossvalidate`
  imports every other dialect's built declarations. Don't switch it back to
  `--workspaces` (alphabetical order builds `crossvalidate` too early).
- **The release path runs standard gates, not the dogfood chain.** `publish.yml`
  runs `build`/`typecheck`/`lint`/`format:check`/`test`, **not** `npm run
validate`'s `check:*` gates. Those are eess's PR-time self-validation (run by
  `ci.yml`); they pull in the dialect CLIs and a non-vacuity meta-check that
  don't belong in the release path.

## One-time setup per package (done for the six 0.x packages; owed once for the four 1.0 adds)

npm trusted publishing is configured **per package**, and a package must exist on
npm before you can configure it — so a brand-new package needs a first publish
by another means (chicken-and-egg).

For each **new** `@nielspeter/eess-*` package:

1. **First publish manually**, once, from a machine logged in to npm
   (`npm login`, then `npm publish --workspace packages/<dir> --access public`).
   This will prompt for your 2FA/OTP in a real terminal.
2. On **npmjs.com → the package → Settings → Trusted Publisher → GitHub
   Actions**, add:
   - **Organization or user:** `nielspeter`
   - **Repository:** `eess`
   - **Workflow filename:** `publish.yml`
   - **Environment:** _(leave blank)_
   - **Allowed actions:** check **Allow `npm publish`**

   (Each save requires a 2FA code.)

After that, the package releases tokenlessly through the workflow like the rest.

**The four packages 1.0 adds** — `@nielspeter/eess-binding` and its platform packages
`@nielspeter/eess-binding-linux-x64-gnu`, `-linux-arm64-gnu` and `-darwin-arm64` — cannot take
step 1 as written. The platform packages are built only by `publish.yml` (two of the three on
runners this machine is not), and a hand-published `1.0.0` of the binding would make the workflow
skip it, so the release's own `1.0.0` would ship without provenance, permanently. Each therefore gets
a **placeholder** first: a `0.0.0` holding only a `package.json` and a README, published by hand once,
deprecated at once, so that trusted publishing can be configured and every real version comes from
the workflow. **Done for all four on 2026-12-12.** Three things the first run met, for the next
package that needs this:

- Run it in a **real terminal**. With 2FA, npm waits for the browser approval only when it has
  one; from a script whose output is piped, or a non-interactive shell, it fails at once with `EOTP`.
- npm **stages** a 2FA-approved publish as `0.0.0-stage` and promotes it to `0.0.0` a minute or two
  later; a deprecate before then is a 404. Wait until `npm view <name>@0.0.0` answers, then
  deprecate both with one range: `npm deprecate "<name>@0.0.0-stage || 0.0.0" "<message>"`.
- A brand-new package's first version takes `latest` whatever `--tag` says. That is harmless here:
  the workflow's `1.0.0` takes `latest`.

Step 2 for these four names the environment too (**Environment:** `release`, or
`npm trust github <name> --file publish.yml --repo nielspeter/eess --env release --allow-publish`),
so a publish of them needs both a `v*` tag and the `release` environment's approval; the six older
packages trust `publish.yml` with no environment.

## Versioning

Packages version independently via changesets (`.changeset/config.json`), but in
practice we bump the family together so the six stay in lockstep at a common
version. Internal dependency RANGES are rewritten automatically
(`updateInternalDependencies: patch` is the threshold for that rewrite — it does
**not** control how strongly a dependent's version is bumped, which changesets
hard-codes to `patch`; see "Signalling a breaking change").
