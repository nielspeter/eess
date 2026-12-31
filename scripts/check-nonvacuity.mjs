#!/usr/bin/env node
/**
 * NON-VACUITY HARNESS (plan 0060 Phase 6).
 *
 * A dogfood gate that passes because it inspects nothing (green-but-empty) is
 * worse than no gate: it manufactures false confidence. This harness proves that
 * every FIXTURE below fails when fed deliberately-violating input (bug 0127:
 * "every gate actually FAILS" over-claimed — most fixtures prove their own
 * condition fires or a shipped preset fires over a hand-built fixture corpus,
 * not that the real `check:*` invocation invokes it. `arch`, `internal arch`,
 * `baseline`, `release/gate-fails-the-build` (bug 0106), and — since bug 0127
 * — `corpus/links/*` and `corpus/pointers` genuinely drive the production
 * script or CLI; everything else is one tier weaker. Neither the per-row
 * output nor "N fixtures fired" below distinguishes the two — read the tier
 * from this list, not from a fixture having exited 1).
 * Each gate is run against a hand-crafted bad input and asserted to exit 1 (and,
 * where possible, to name the specific rule that fired).
 *
 * Gate → violating input → rule that must fire:
 *   arch          packages/core/src/__nonvacuity_probe__.ts imports the raw
 *                 `typescript` compiler API → eess/adr002-no-raw-typescript.
 *   arch/md-one-link-resolver (plan 0404)
 *                 packages/md/src/conditions/resolve.ts gains a bare `'path'`
 *                 import (the spelling a ban on `'node:path'` alone missed) →
 *                 eess/md-one-link-resolver, on that file.
 *   arch/md-one-field-reading (plan 0624)
 *                 packages/md/src/builders/docs.ts gains an import of model/field-verdict.js
 *                 → eess/md-one-field-verdict on field-verdict.ts, naming the importer.
 *                 (The resolver's rule, eess/md-one-field-resolver, went with
 *                 model/field-resolve.ts: the engine resolves a field, ADR-025.)
 *   arch/md-rules-import-only-the-root (ADR-022 clause 3)
 *                 packages/md/src/rules/adr.ts gains a `../model/prose.js` import →
 *                 md/rules-import-only-the-root, on that file and naming the module;
 *                 rules/ledger.ts gains a second edge, `../model/fields.js` → the
 *                 same rule on ledger.ts naming it (the exclusion stays per module);
 *                 rules/ledger.ts loses its `../native-functions.js` import, leaving its
 *                 exclusion with nothing to match → the same rule, naming the exclusion
 *                 (ADR-028 clause 6).
 *   arch/one-code-block-tag-comparison (bug 0426, ADR-019 C3)
 *                 packages/md/src/__nonvacuity_probe_tag__.ts compares `.lang`
 *                 three ways (`===`, a bare method call on it, `switch`), one probe
 *                 per branch of the matcher → eess/one-code-block-tag-comparison; a
 *                 probe asking only `.lang === null` must exit 0.
 *   arch/md-one-html-attribute-reader (plan 0580 D10)
 *                 the same probe file holds one regex per alternative the matcher
 *                 claims (`href`, `src`, `<a`, `<\/a`) and a quiet one → the rule
 *                 fires on exactly lines 1 to 4.
 *   internal arch packages/core/src/__nonvacuity_probe_catch__.ts has a silent
 *                 `catch {}` → eess/no-silent-catch. (The clean direction is
 *                 `check:arch`'s own run in CI's `test` job, bug 0656.)
 *   baseline      packages/core/src/__nonvacuity_probe_eval__.ts has a function
 *                 calling `eval()` → preset/recommended/no-eval (the shipped
 *                 `recommended` preset run against our source by check:baseline).
 *   diagram       scripts/nonvacuity/bad-diagram.mmd has a class with no
 *                 <<kernel>> stereotype → diagram/kernel-stereotype.
 *   spec          scripts/nonvacuity/bad-spec.rules.ts → spec/nonvacuity-probe.
 *   crossval      scripts/nonvacuity/ghost-diagram.mmd declares a class absent
 *                 from the kernel code → crossval/diagram-completeness, in the
 *                 diagram→code direction specifically.
 *   crossval/gk   the gherkin-ts `red` fixture project cites scenarios absent
 *                 from the feature set → crossval/scenario-tests-resolve.
 *   crossval/md-gherkin (plan 0096)
 *                 scripts/nonvacuity/bad-md-gherkin/cites-missing-scenario.md
 *                 cites a real feature file with a scenario title absent from
 *                 it → crossval/scenario-citations-resolve, the title-missing
 *                 submode specifically.
 *   crossval/md-mermaid (plan 0096, extended by bug 0209)
 *                 eight fixtures under scripts/nonvacuity/bad-md-mermaid/, all
 *                 → crossval/embedded-diagram, covering five distinct submodes:
 *                 {drifted,emptied}-diagram.md are the leftUnmatched and
 *                 rightUnmatched COMPARISON submodes; directive-diagram.md and
 *                 mixed-diagram.md are the fence SELECTOR (a themed class
 *                 diagram must not be dropped; a foreign fence must be skipped
 *                 without dropping the document); unparseable-diagram.md is the
 *                 PARSE-FAILURE path; nested-diagram.md is the DOCUMENT MODEL
 *                 (a diagram in a list item, bug 0290). clean-diagram.md is the
 *                 sanity direction.
 *   crossval/md-mermaid-er (plan 0214, fixture tier) scripts/nonvacuity/bad-md-mermaid-er/
 *                 themed-er.md holds an erDiagram behind a %%{init}%% directive with an
 *                 attribute its table lacks → crossval/table-er-agree (bug 0210).
 *   corpus/adr    scripts/nonvacuity/bad-adr/adr/999-bad.md declares tier 9 →
 *                 adr/valid-tiers.
 *   corpus/ledger/{state-under-another-label,no-readable-state}
 *                 (bug 0444) scripts/nonvacuity/bad-ledger-label/: a `Status:` record beside
 *                 a `State:` one, and a folder with no state at all.
 *   corpus/dead-root (bug 0465) scripts/nonvacuity/bad-corpus-dead-root.mjs: a mistyped
 *                 root beside a live one must be refused, naming it.
 *   corpus/declared-block/{label-near-miss,section-near-miss,reference-declaration,
 *                 empty-declaration,unread-label,nested-declaration,annotated-child,
 *                 inner-label,stands-alone,formatted-label}
 *                 (plan 0405) scripts/nonvacuity/bad-declared-block/ holds one
 *                 document per declaration finding, plus the nested shape whose
 *                 parent once swallowed a label unread and the annotated item that
 *                 once escaped its declaration; each row asserts its own finding's
 *                 message on its own file — all ten share one rule id.
 *   corpus/code-block-parse/{invalid-verdict,malformed-verdict,zero-blocks,no-markdown,
 *                 no-identity,no-canaries,canary-valid,parser-hangs,parser-throws,
 *                 dropped-block,capitalised-tag,unrecognised-verdict,forged-facts,
 *                 canary-may-pass,sync-overrun,cannot-be-excluded}
 *                 (plan 0412, fixture tier) scripts/nonvacuity/bad-code-block-parse.mjs
 *                 drives parseCodeBlocks + codeBlocks().should().parse() with a stub
 *                 parser over bad-code-block-parse/; each row asserts its own finding's
 *                 message — the instrument rows share one rule id.
 *   api/{builder-method-undescribed,step-without-a-kind,description-edited,
 *                 description-missing,step-class-unrecorded,recorded-and-not-exported,
 *                 builder-in-another-form,type-without-a-word,word-that-says-less,
 *                 type-without-a-name,asked-of-what-is-not-described,exception-stale,
 *                 doc-no-python-author-reads,
 *                 generated-method-edited,element-differs,elements-the-engine-does-not-say,
 *                 element-not-described,host-without-a-dialect,not-yet-stale,not-yet-without-a-home}
 *                 (plan 0686 tasks 76 and 108, fixture tier) scripts/nonvacuity/bad-api.mjs calls check-api.mjs's
 *                 `apiFindings` with the defect in its overlay, so no file is touched; each row asserts
 *                 its own findings' rule ids and messages, and a row that plants several forms at once
 *                 (builder-in-another-form, word-that-says-less, exception-stale, doc-no-python-author-reads,
 *                 not-yet-without-a-home) asks for each.
 *   mermaid-parses/{manifesto-break,stale-exclusion,no-block,dot-directory,unsafe-path,
 *                 untracked,deleted-file}
 *                 (plan 0427, production script) scripts/check-mermaid-parses.mjs, the repo's own
 *                 gate. manifesto-break adds a dangling `Route -->` to docs/manifesto.md's graph
 *                 block and asserts the finding sits on that line; the other five run the gate
 *                 from a scratch git repository: exclusions holding only valid blocks, every
 *                 block excluded, a broken block under `.claude/`, a path with a glob
 *                 character, and a broken block in a file not yet added.
 *   corpus/mermaid-parser/* (plan 0413, fixture tier) scripts/nonvacuity/bad-mermaid-parser.mjs
 *                 drives parseCodeBlocks with mermaidParser() over bad-mermaid-parser/, or with
 *                 the built create-mermaid-parser.js over a scratch copy of the built worker
 *                 with a stub, absent or real mermaid; each row asserts its own cause or line.
 *                 The dom-shim row first rewrites a file of packages/mermaid/dist
 *                 (MERMAID_PARSER_SABOTAGE), the ok-wins and line-map/* rows name the engine's
 *                 mutant (withEngineMutant; the outcome table is the engine's, finding 5956); each passes when the fixture goes red on a fine block. A killed run can leave a dist file sabotaged, which
 *                 check:integrity cannot see (dist is untracked); every sabotage reds, never
 *                 greens, and the next build restores it.
 *   corpus/adr-extends/{one-way,list-item,every-label-removed} (production script — bug 0127)
 *                 (plan 0406) ADR-010 rewritten with no link to ADR-014 → a
 *                 corpus/adr-extends-linked-back finding on ADR-014 naming ADR-010;
 *                 ADR-009 rewritten with no link to ADR-016 → the same, on ADR-016's
 *                 list-item declaration, naming ADR-009;
 *                 every ADR that declares one rewritten without its `**Extends:**` line
 *                 (found, not listed: ADR-021 is the third) → that rule's zero-examined finding.
 *   corpus/linked-back/* (plan 0406) scripts/nonvacuity/bad-linked-back/ holds one
 *                 folder per finding cause and shape; each row asserts its exact
 *                 finding set, so a missing and an extra finding both fail it.
 *   corpus/links/site, corpus/links/repo-native (production script — bug 0127)
 *                 a probe planted under docs/ and under work/bugs/ respectively
 *                 links a missing file, and the PRODUCTION `scripts/check-corpus.mjs`
 *                 is run with `--format json` for `firedOn`'s rule+file identity
 *                 → corpus/broken-links, one row per routing region bug 0086 split
 *                 `broken` into. Since bug 0548 both of the gate's exits read one
 *                 verdict, so the json run is the exit CI judges too, and
 *                 corpus/terminal-exit proves the no-flags exit statement itself.
 *   corpus/pointers (production script — bug 0127)
 *                 a probe cites a line that does not exist and the PRODUCTION
 *                 `scripts/check-corpus.mjs` is run as above →
 *                 corpus/pointers-resolve.
 *   corpus/proposal-plan-linkage, corpus/proposal-ruling-unparseable,
 *   corpus/proposal-implements-discriminates, corpus/plan-implements-unparseable,
 *   corpus/plan-implements-unresolved (production script — bug 0141 / plan 0142)
 *                 ephemeral probes under work/proposals/ and work/plans/, the
 *                 real `scripts/check-corpus.mjs` run as
 *                 corpus/links/pointers above → corpus/accepted-proposal-uncited,
 *                 corpus/proposal-ruling-unparseable, the prose-vs-declared
 *                 discrimination, corpus/plan-implements-unparseable,
 *                 corpus/plan-implements-unresolved. (Omitted from this table
 *                 when first added — found again, fixed here, plan 0145.)
 *   corpus/proposal-ruling-module (bug 0141 / plan 0142)
 *                 direct assertions on scripts/lib/proposal-ruling.mjs's own
 *                 exports — one tier weaker (proves the module, not that
 *                 check-corpus.mjs invokes it; the five rows above cover that).
 *   crossval/adr-citations-empty (production script — bug 0400)
 *                 a throwaway adr/ whose one ADR cites no test, the real
 *                 `scripts/check-crossval.mjs` pointed at it via
 *                 EESS_CROSSVAL_ADR_ROOT → crossval/adr-citations-resolve's
 *                 .expectNonEmpty() finding.
 *   crossval/scenario-exemption-stale, crossval/scenarios-covered-e2e
 *   (production script — proposal 005 / plan 0145)
 *                 a throwaway specs/ directory per scenario, the real
 *                 `scripts/check-crossval.mjs` pointed at it via
 *                 EESS_CROSSVAL_GHERKIN_ROOT and run both ways, json and the
 *                 no-flags invocation → crossval/scenario-exemption-stale,
 *                 crossval/scenarios-covered (closing one of bug 0112's three
 *                 named rows).
 *   review-harness  scripts/nonvacuity/bad-review-harness/ carries foreign-project
 *                 tokens → check-review-harness.mjs.
 *   work/numbers  scripts/nonvacuity/bad-numbers/ claims one number in two lanes
 *                 → kit/scripts/next-number.mjs --check.
 *   release       scripts/nonvacuity/bad-release.mjs drives the release gate's
 *                 pure core with a changed-but-undeclared package and a
 *                 changeset naming a package that does not exist →
 *                 release/changed-package-needs-changeset +
 *                 release/changeset-names-real-package. Synthetic inputs, no git:
 *                 the diff half is the impure shell in check-release.mjs, and its
 *                 failure mode is a hard error on an unresolvable base ref rather
 *                 than a silent green. Since bug 0184 it also drives
 *                 release/breaking-needs-major: a changeset whose body declares a
 *                 break while the package that owns it does not take `major`.
 *   vacuity-matrix (plan 0088 Phase 4a)
 *                 scripts/nonvacuity/bad-vacuity-matrix.mjs runs a mutated COPY
 *                 of the real scripts/vacuity-matrix.mjs with its KNOWN_FAIL_OPEN
 *                 ratchet stripped to `[]`, turning schemaFromSDL()'s already-
 *                 real, already-ratcheted fail-open into an unratcheted one →
 *                 the mutated matrix must exit 1 naming exactly that export.
 *   vacuity-matrix/{sibling-fail-open,unaccounted-export,stale-entry,probe-crash} (bug 0403)
 *                 scripts/nonvacuity/bad-vacuity-matrix-sibling.mjs mutates a copy so a sibling
 *                 dialect's probe passes silently, or an export drops out of the accounted list.
 *
 * THE FIXTURE CONTRACT (bug 0109). A node fixture must print its own
 * `bad-<name>:` sentinel on EVERY exit path, and exit 1 only for the specific
 * violation its gate is named for — 2 for any unexpected error, 0 when it found
 * nothing. `gateNode` disbelieves an exit code that arrives without the
 * sentinel, because node also exits 1 on an unhandled throw, a syntax error and
 * a failed module resolution; and a top-level import resolves before the
 * fixture's own try/catch, so only the harness can prove the fixture ran. Where
 * a preset bundles several checks, "it threw" is not enough either: assert the
 * violation's `ruleId` (and, for a two-directional check, its direction), or the
 * gate stays green when the rule it names is deleted.
 *
 * The fixture must also PRINT that identifier — `gateNode`'s second argument is
 * asserted against the output, not just displayed (bug 0110), so a fixture that
 * exits 1 for some other reason cannot answer for the gate it is listed under.
 *
 * `harness self-check` and `gate coverage` are instruments, not measurements.
 * The first feeds gateNode four bad stubs — three that crash without printing a
 * sentinel, one that runs cleanly and exits 1 for the WRONG rule — and requires
 * every one to be REJECTED (liveness and identity, proven separately). The
 * second asserts that every `check:*` in package.json has a gate row or a stated
 * waiver, so deleting a row can no longer be a silent, green change. Both are
 * excluded from the gate count so the denominator stays honest.
 *
 * The ephemeral probe files are created just before their run, deleted in a
 * finally block, and swept at startup so a prior crash can never leave one in
 * packages/core/src or scripts/nonvacuity/. The count used to be written out as
 * "four" and went stale the first time one was added; it is not written out any
 * more. `bad-waived-gates.mjs` plants its own probes and has the finally, the
 * signal handlers AND a startup sweep (`bad-waived-gates.mjs:107`) — an earlier
 * version of this paragraph said it had no sweep, which was wrong, though its
 * conclusion held for a different reason. `SIGKILL` defeats all three, and the
 * sweep that recovers from that is reachable only through THIS script, the
 * slowest gate in the repo, so `check:fast` never reaches it. Every such name
 * starts with `__nonvacuity_probe`, so `.gitignore` catches it — which also
 * means `git status` shows a clean tree while other gates red on a file the
 * reader cannot find. `check:integrity` now names a leftover for what it is
 * (bug 0231); before that it was reported as a genuine defect by whichever rule
 * it happened to trip. Everything else is a committed
 * fixture under scripts/nonvacuity/. Uses only node builtins + the workspace
 * packages.
 *
 * Run: `node scripts/check-nonvacuity.mjs` (`npm run check:nonvacuity`, and in
 * the `validate` chain). Exits 0 iff every fixture fired on its violating input.
 */
import { spawnSync } from 'node:child_process'
import {
  writeFileSync,
  rmSync,
  readFileSync,
  readdirSync,
  mkdirSync,
  mkdtempSync,
  copyFileSync,
  existsSync,
} from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { fileURLToPath } from 'node:url'
import { basename, dirname, join, posix } from 'node:path'
// Read, not duplicated: these are the sets that decide whether a kernel symbol
// owes a dialect a re-export, and the aggregation fixture's payload guard has to
// ask the same question the rule asks.
import { KERNEL_INTERNAL, KERNEL_PRIVATE_BEFORE_THE_SPLIT } from './lib/kernel-surface.mjs'
import { ALLOWLIST } from './lib/family-re-exports.mjs'
import { BUN_BREAKS, checkBunLoadJob } from './check-bun-load.mjs'
import {
  MERGE_ENV,
  REPORT_ENV,
  SHARD_ENV,
  checkNonvacuityJobs,
  corpusRuleIdSources,
  corpusRuleIds,
  digestOf,
  duplicateNames,
  mergeShardReports,
  parseShard,
  selectShard,
  shardTimes,
  unevenlyProven,
} from './lib/nonvacuity-shards.mjs'
// Plan 0662: the gate is loaded the first time a row runs it, synchronously (`require` of an ES
// module, Node 24), never at the top. The merge job, and the shard runs its own tests start, run on
// Node builtins alone with no `npm ci` (`.github/workflows/ci.yml`, the `nonvacuity` job): a load at
// the top made both fail to start (PR #346's first two CI runs).
const requireHere = createRequire(import.meta.url)
let corpusGate
function gateModule() {
  corpusGate ??= requireHere('./check-corpus.mjs')
  return corpusGate
}
const runCheckCorpus = (argv, options) => gateModule().runCheckCorpus(argv, options)
const resetCommentSuppression = () => gateModule().resetCommentSuppression()
const parseMemoStats = () => gateModule().parseMemoStats()
const clearRegisteredCaches = () => gateModule().clearRegisteredCaches()
// Bug 0666: how many texts a warm in-process corpus run may parse. The agreement check's probe adds
// one document; a cold memo parses the whole corpus, some 700.
const WARM_PARSES = 5
const SHARD_TESTS_LINK = 'node --test scripts/lib/nonvacuity-shards.test.mjs'

const repoRoot = join(dirname(fileURLToPath(import.meta.url)), '..')
const EESS_TS = join(repoRoot, 'node_modules', '.bin', 'eess-ts')
const EESS_MERMAID = join(repoRoot, 'node_modules', '.bin', 'eess-mermaid')

// Plan 0089 — family.rules.ts's one rule, `family/re-export-complete`.
// Dialect isolation is `arch.rules.ts`'s own job (its non-vacuity coverage
// lives there, untouched) — family.rules.ts no longer duplicates it (review
// found the duplication after the first build; removed). Re-export
// completeness mutates real entry points instead of a throwaway probe — see
// `withMutatedFile`'s own docstring for why.
const FAMILY_REEXPORT_INDEX_TARGET = join(repoRoot, 'packages', 'md', 'src', 'index.ts')
// Plan 0404: the condition module that must resolve links only through resolveLink.
const MD_LINK_CONDITION_TARGET = join(repoRoot, 'packages', 'md', 'src', 'conditions', 'resolve.ts')
const MD_RULES_ADR_TARGET = join(repoRoot, 'packages', 'md', 'src', 'rules', 'adr.ts')
const MD_RULES_LEDGER_TARGET = join(repoRoot, 'packages', 'md', 'src', 'rules', 'ledger.ts')
const FAMILY_REEXPORT_CROSSVALIDATE_TARGET = join(
  repoRoot,
  'packages',
  'crossvalidate',
  'src',
  'files.ts',
)
// A NON-entry file in md's own package — proves the index.ts-shape check
// really aggregates the whole package's imports (packageSourceFiles in
// family-re-exports.mjs), not just the entry file's own. Found in review
// (enforcement, live sabotage): the first two probes above both mutate the
// entry file itself, so neither depends on that aggregation at all — the
// entry's own re-export set and its own import set are the same file, so a
// probe restricted to it can't tell a genuine whole-package scan from one
// silently collapsed to `[entry]` only. Corrupting that one line left both
// existing probes green AND made a REAL regression (deleting a re-export
// for a symbol only used elsewhere in the package) go fully undetected.
const FAMILY_REEXPORT_AGGREGATION_TARGET = join(
  repoRoot,
  'packages',
  'md',
  'src',
  'model',
  'document.ts',
)

const PROBE_ARCH = join(repoRoot, 'packages', 'core', 'src', '__nonvacuity_probe__.ts')
const PROBE_TAG = join(repoRoot, 'packages', 'md', 'src', '__nonvacuity_probe_tag__.ts')
// Bug 0287: a fifth copy of the fence regex, one per root the check walks. `.mjs`, not `.ts`: the
// packages' tsconfigs take `src/**/*.ts`, so a `.ts` probe reds `eess-ts` first and `check:arch`'s
// `&&` would never reach the check under test.
const PROBE_FENCE_PKG = join(repoRoot, 'packages', 'md', 'src', '__nonvacuity_probe_fence__.mjs')
const PROBE_FENCE_SCRIPT = join(repoRoot, 'scripts', '__nonvacuity_probe_fence__.mjs')
/**
 * A rule file whose one builder hands back a bare array — plan 0263 Phase 2.
 *
 * **Under `scripts/nonvacuity/`, not the repo root.** `.gitignore` hides every
 * `__nonvacuity_probe*` file, and `check:integrity`'s leftover sweep walks a
 * fixed list of roots (`scripts/check-workspace-integrity.mjs`) that does not
 * include the repo root — so a probe left there by a killed run is invisible to
 * `git status` AND to the gate that exists to name it, which is bug 0231's exact
 * shape. Measured by a review of this phase's first cut, which put it at the
 * root. The CLI takes a path, so the probe works equally well from a swept
 * directory.
 */
const PROBE_BARE_RULES = join(repoRoot, 'scripts', 'nonvacuity', '__nonvacuity_probe_bare.rules.ts')
/** The offending shape: a builder that hands back a bare array. */
const BARE_BUILDER = 'export default [{ violations: () => [] }]\n'
/** The same rule file, honest — the control every door must stay green over. */
const HONEST_BUILDER =
  "import { collectResult } from '@nielspeter/eess'\n" +
  'export default [{ violations: () => collectResult([], { examined: 7 }) }]\n'
// The baseline artifact and the --fix target live under `scripts/nonvacuity/`
// for the same reason PROBE_BARE_RULES does: at the repo root `.gitignore`'s
// `**/__nonvacuity_probe*` hides a leftover from `git status`, and
// `check:integrity`'s probeRoots do not include ROOT — bug 0231's shape. This
// directory is a probeRoot and is swept below, so a killed run is named.
const PROBE_BASELINE_OUT = join(
  repoRoot,
  'scripts',
  'nonvacuity',
  '__nonvacuity_probe_baseline.json',
)
const PROBE_FIX_TARGET = join(repoRoot, 'scripts', 'nonvacuity', '__nonvacuity_probe_target.txt')
const PROBE_MERMAID_RULES = join(
  repoRoot,
  'scripts',
  'nonvacuity',
  '__nonvacuity_probe_mermaid.rules.ts',
)
const PROBE_CATCH = join(repoRoot, 'packages', 'core', 'src', '__nonvacuity_probe_catch__.ts')
const PROBE_REGISTRY = join(repoRoot, 'packages', 'core', 'src', '__nonvacuity_probe_registry__.ts')
const PROBE_EVAL = join(repoRoot, 'packages', 'core', 'src', '__nonvacuity_probe_eval__.ts')
// Bug 0127: corpus/links must prove BOTH routing regions (bug 0086's
// site-vs-repo-native split), and corpus/pointers must drive the production
// script — not a private rebuilt copy. One probe per region/rule, planted in
// real corpus roots (never packages/*/src, so these never collide with the
// three probes above). Distinct basenames per probe (review found on this fix
// itself, 2026-08-14): with a shared basename, `firedOn`'s fragment match
// can't tell which region a violation came from — sound only because the two
// probes are never co-present, a fact three separate reviewers independently
// flagged as circumstantial rather than structural.
const PROBE_CORPUS_LINK_SITE = join(repoRoot, 'docs', '__nonvacuity_probe_site__.md')
// Bug 0548: the terminal-exit row's probe, its own file so no other row's probe is touched.
const PROBE_CORPUS_TERMINAL_EXIT = join(repoRoot, 'docs', '__nonvacuity_probe_terminal_exit__.md')
// Plan 0662: the in-process agreement check's probe.
const PROBE_CORPUS_AGREEMENT = join(repoRoot, 'docs', '__nonvacuity_probe_agreement__.md')
const PROBE_CORPUS_LINK_REPO = join(repoRoot, 'work', 'bugs', '__nonvacuity_probe_repo__.md')
const PROBE_CORPUS_POINTER = join(repoRoot, 'docs', '__nonvacuity_probe_pointer__.md')
// Bug 0108's Lanes binding. The forward direction plants a DIRECTORY (a lane the
// map does not list); the reverse needs a row naming a directory that is absent,
// which means editing `work/README.md` itself — a real file, so it is mutated and
// restored rather than probed.
const PROBE_LANE_DIR = join(repoRoot, 'work', '__nonvacuity_probe_lane__')
const PROBE_LANE_FILE = join(PROBE_LANE_DIR, 'placeholder.md')
const PROBE_CORPUS_INERT_EXCLUSION_DIR = join(repoRoot, 'work', '__nonvacuity_probe_inert_excl__')
const PROBE_CORPUS_INERT_EXCLUSION = join(PROBE_CORPUS_INERT_EXCLUSION_DIR, 'table.md')
const PROBE_CORPUS_POINTER_AMBIGUOUS = join(
  repoRoot,
  'docs',
  '__nonvacuity_probe_pointer_ambiguous__.md',
)
// Directly under `work/`, NOT inside a lane (bug 0249). The repo-native link
// probe above lives in `work/bugs/`, which was a root before that fix — so it
// proves the repo-native branch is wired and says nothing about whether the
// widened root is. Revert `ROOTS` to the three lane globs and this is the row
// that reds; every other corpus row stays green, which is exactly how the gap
// went unnoticed for as long as it did.
const PROBE_CORPUS_WORK_ROOT = join(repoRoot, 'work', '__nonvacuity_probe_work_root__.md')
// NESTED one directory down, on purpose. A probe sitting directly under `work/`
// is still matched by `work/*`, so narrowing the root to `['work/*', …lanes]`
// leaves the flat link probe firing and its row green while every future nested
// directory silently leaves the corpus — measured. Recursive default-coverage is
// the property the widening was argued for, so the probe has to sit where only
// `**` reaches.
const PROBE_CORPUS_WORK_POINTER_DIR = join(repoRoot, 'work', '__nonvacuity_probe_nested__')
const PROBE_CORPUS_WORK_POINTER = join(PROBE_CORPUS_WORK_POINTER_DIR, 'pointer.md')
// Plan 0459: a record number claimed twice. In a directory of its own, because the rule keys a
// file whose name starts with digits and the probe's path must still carry `__nonvacuity_probe`.
const PROBE_CORPUS_DUP_DIR = join(repoRoot, 'work', '__nonvacuity_probe_dup__')
// A COPY of the real gate with one const widened — not a document probe. The
// frozen list is a hard-coded config, so nothing a probe file can contain will
// exercise the guard that reads it; running a mutated copy of the script from
// its own directory keeps `./lib/*` resolution and the cwd-derived corpus root
// byte-identical, so what runs is the production body and not a re-creation of
// it (bug 0127's rule).
const PROBE_CORPUS_FROZEN_SCRIPT = join(repoRoot, 'scripts', '__nonvacuity_probe_frozen__.mjs')
// Bug 0675: the gate's two other start-up refusals, each by a copy of the gate with one const
// changed, as the frozen-scope row runs it.
const PROBE_CORPUS_UNCLASSIFIED_SCRIPT = join(
  repoRoot,
  'scripts',
  '__nonvacuity_probe_unclassified__.mjs',
)
const PROBE_CORPUS_SITE_OPTS_SCRIPT = join(
  repoRoot,
  'scripts',
  '__nonvacuity_probe_site_opts__.mjs',
)
// Plan 0216's board↔file Ruling rule needs BOTH halves of a disagreement: a
// proposal file with a Ruling, and a board row claiming a different one. So the
// probe is a planted proposal plus an appended board row — not a mutation of a
// real row, which would hard-code whatever verdict 006 happens to carry today.
const PROBE_CORPUS_BOARD_PROPOSAL = join(
  repoRoot,
  'work',
  'proposals',
  '__nonvacuity_probe_998-board__.md',
)
const PROBE_CORPUS_PROPOSAL_DUP = join(
  repoRoot,
  'work',
  'proposals',
  '__nonvacuity_probe_003-dup__.md',
)
const PROBE_CORPUS_PROMOTED = join(
  repoRoot,
  'work',
  'proposals',
  'promoted',
  '__nonvacuity_probe_997-promoted__.md',
)
// Plan 0142 (closing bug 0141): no leading digits in the basename — unlike
// the real 001-005 proposals, so proposalNumberFromPath() can never collide
// with a real proposal number (testing review's fixture-numbering finding).
const PROBE_CORPUS_PROPOSAL_UNCITED = join(
  repoRoot,
  'work',
  'proposals',
  '__nonvacuity_probe_proposal__.md',
)
// Bug 0288: the same accepted proposal, with its ruling below a four-backtick example.
const PROBE_CORPUS_PROPOSAL_FENCED = join(
  repoRoot,
  'work',
  'proposals',
  '__nonvacuity_probe_proposal_fenced__.md',
)
const PROBE_CORPUS_RULING_UNPARSEABLE = join(
  repoRoot,
  'work',
  'proposals',
  '__nonvacuity_probe_ruling__.md',
)
// A second pair, digit-bearing on purpose (9001) — unlike the two probes
// above, this one must exercise the real number-keyed join, not the
// null-key fallback (branch review, architect M7).
const PROBE_CORPUS_PROPOSAL_MATCHED = join(
  repoRoot,
  'work',
  'proposals',
  '__nonvacuity_probe_9001-matched__.md',
)
const PROBE_CORPUS_PLAN_IMPLEMENTS = join(
  repoRoot,
  'work',
  'plans',
  '__nonvacuity_probe_implements__.md',
)
// Second-round branch review (architect, customer, enforcement — all three,
// enforcement by mutation): the two checks added in the FIRST fix round
// (corpus/plan-implements-unparseable, corpus/plan-implements-unresolved)
// shipped with no non-vacuity coverage at all — gateCoverage() asserts
// per-script, not per-rule-id, so a new rule inside an already-covered
// script is invisible to it. Deleting either check's spread from `problems`
// left check:nonvacuity green. These two probes close that.
const PROBE_CORPUS_PLAN_IMPLEMENTS_UNPARSEABLE = join(
  repoRoot,
  'work',
  'plans',
  '__nonvacuity_probe_implements_unparseable__.md',
)
const PROBE_CORPUS_PLAN_IMPLEMENTS_UNRESOLVED = join(
  repoRoot,
  'work',
  'plans',
  '__nonvacuity_probe_implements_unresolved__.md',
)

/** Run a command from the repo root and capture combined stdout+stderr + exit code. */
function sh(cmd, args) {
  // Force deterministic terminal-format output from the child CLIs: under
  // GitHub Actions, `--format auto` switches to `::error` annotations whose
  // text differs from the terminal renderer (e.g. it never contains the
  // literal "silent catch" phrase gateInternalArch greps for), so this
  // meta-check failed in CI while passing locally. The gates assert on output
  // substrings, so the child format must not vary by environment.
  const env = { ...process.env }
  delete env.GITHUB_ACTIONS
  delete env.CI
  const r = spawnSync(cmd, args, { cwd: repoRoot, encoding: 'utf8', env })
  if (r.error) return { code: 2, out: String(r.error.message), stdout: '', stderr: '' }
  // status is null when the process was killed by a signal — treat as harness error.
  const stdout = r.stdout ?? ''
  const stderr = r.stderr ?? ''
  // `out` is the merged view (for prose assertions); stdout is kept separate so a
  // gate can JSON.parse it — the CLIs put machine output on stdout and their
  // scan summaries on stderr (bug 0110).
  return { code: r.status ?? 2, out: stdout + stderr, stdout, stderr }
}

/**
 * Violations from a CLI run with `--format json`.
 *
 * `eess-ts check --format json` emits ONE pretty-printed document per failing
 * rule, concatenated — a JSON *stream*, not a document, so `JSON.parse` on the
 * whole of stdout throws as soon as two rules fail. Accumulate lines and parse
 * at each top-level `}`. Returns [] when nothing parses, which fails the
 * caller's assertion — the safe direction.
 */
function violationsOf(r) {
  const out = []
  let buf = ''
  for (const line of (r.stdout ?? '').split('\n')) {
    if (buf === '' && line.trim() === '') continue
    buf += buf === '' ? line : '\n' + line
    if (line === '}') {
      try {
        const doc = JSON.parse(buf)
        out.push(...(Array.isArray(doc) ? doc : (doc?.violations ?? [])))
        buf = ''
      } catch {
        // not a complete document yet — keep accumulating
      }
    }
  }
  return out
}

/**
 * True when ONE violation carries the rule and (optionally) the file and the
 * element. The element arm matters for probes that mutate a SHARED file: keying
 * only on `ruleId` + `work/proposals/PROPOSALS.md` means a genuine board drift
 * on a real row could answer for the probe (testing review, plan 0216).
 */
/**
 * Every rule id some fixture asserted on, collected as the run happens.
 *
 * `firedOn` is the one place an in-harness fixture names the rule it proves, so
 * it is the one place this needs recording. The audit at the end of this file
 * compares it against the ids `check-corpus.mjs` can actually emit.
 */
const ASSERTED_RULE_IDS = new Set()

function firedOn(r, ruleId, fileFragment, elementFragment) {
  ASSERTED_RULE_IDS.add(ruleId)
  return violationsOf(r).some(
    (v) =>
      v?.ruleId === ruleId &&
      (fileFragment === undefined || String(v?.file ?? '').includes(fileFragment)) &&
      (elementFragment === undefined || String(v?.element ?? '').includes(elementFragment)),
  )
}

/**
 * `firedOn` plus the discriminator a payload-injecting probe needs.
 *
 * Exit 1 and a rule id on a file is satisfied by ANY other gap in that package,
 * so a probe whose injected payload violates nothing still certifies green,
 * carried by an unrelated regression. Measured by a testing review on the
 * aggregation probe: dropping md's `validateOverrides` re-export and injecting a
 * symbol md already carries left the row green on a dead payload.
 *
 * The finding names the symbol, so the discriminator was always available. Read
 * it off the PARSED violation, never the rendered stream — `--format json`
 * escapes the message's own quotes, and a first attempt to match `"name"`
 * against stdout reddened the fixture on its own assertion.
 *
 * All three family re-export probes use this. The defect was found in one and
 * fixed in one before a second review round found the other two.
 */
function firedNamingPayload(r, ruleId, fileFragment, payload) {
  ASSERTED_RULE_IDS.add(ruleId)
  return violationsOf(r).some(
    (v) =>
      v?.ruleId === ruleId &&
      String(v?.file ?? '').includes(fileFragment) &&
      String(v?.message ?? '').includes(payload),
  )
}

/** Write a probe file, run `fn`, and always delete the probe afterward. */
function withProbe(path, contents, fn) {
  try {
    writeFileSync(path, contents)
    return fn()
  } finally {
    rmSync(path, { force: true })
  }
}

/**
 * `withProbe` for a probe that must live in a directory of its own — the nested
 * corpus probe, whose whole point is sitting where a non-recursive root cannot
 * reach. Removes the directory, not just the file, so a killed run leaves no
 * empty `work/__nonvacuity_probe_nested__/` behind for `check:arch` to puzzle
 * over. The basename still carries the `__nonvacuity_probe` prefix that
 * `.gitignore` and `check:integrity`'s leftover-probe recovery key on (bug 0231).
 */
function withProbeDir(dir, path, contents, fn) {
  try {
    mkdirSync(dir, { recursive: true })
    writeFileSync(path, contents)
    return fn()
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

/**
 * Sabotage a REAL, existing file — apply `rewrite` to its contents, run `fn`,
 * and always restore the file's exact original content afterward.
 *
 * Throws when `rewrite` is a NO-OP. A sabotage whose pattern silently stopped
 * matching would otherwise run the gate against pristine content, see green,
 * and report the rule as covered — the vacuity this harness exists to catch,
 * in the harness itself.
 *
 * `withMutatedFile(path, injectedLine, fn)` is the prepend special case and
 * delegates here.
 *
 * `withProbe` writes a brand-new throwaway file; that shape doesn't fit
 * `family/re-export-complete` (bug 0089's own rule 2), whose subject must be
 * a real entry point (each dialect's own `src/index.ts`, or a crossvalidate
 * flat file) already declared in the real package — there is nowhere to add a
 * NEW file that would count as a second entry point. Mutating a real one
 * and restoring it, matching this whole session's own established
 * sabotage-then-restore discipline, is the correct shape here instead.
 *
 * Unlike `withProbe`'s throwaway file — which a crash leaves behind but
 * which the startup sweep deletes and `check:integrity` names by path — this
 * mutates a real, tracked source file in place.
 *
 * This paragraph used to call that leftover probe "inert". It is not, and bug
 * 0231 measured why: `.gitignore` carries a `__nonvacuity_probe` glob, so a
 * survivor leaves `git status` clean while `check:arch` reds on a file the
 * reader cannot find. `scripts/check-workspace-integrity.mjs` says so at
 * length, and for a while these two comments in the same chain disagreed
 * about the same fact. The distinction that survives is recoverability, not
 * harmlessness: a leftover probe has a sweep, a corrupted tracked file has
 * none. A SIGINT/SIGTERM/crash
 * mid-mutation would skip the `finally` and leave that file corrupted on
 * disk with no equivalent startup sweep to repair it (review found this —
 * architect + testing, independently). `pendingRestores` + the signal
 * handlers below close that: every in-flight mutation is restorable from a
 * signal, not just from a normal return/throw.
 */
const pendingRestores = new Map()
function restoreAllPending() {
  for (const [path, original] of pendingRestores) writeFileSync(path, original)
  pendingRestores.clear()
}
for (const sig of ['SIGINT', 'SIGTERM']) {
  process.on(sig, () => {
    restoreAllPending()
    process.exit(130)
  })
}
/**
 * The native build's counterpart of a sabotage of eess-md's or eess-mermaid's built JavaScript, which
 * it does not run (findings 4796, 4813): the engine makes the same edit, named in `variable`, for
 * every run `fn` makes, and says so on stderr. The mutants are only in a library built for these rows
 * (finding 4850), which every such run loads (`EESS_BINDING_PATH`). `said()` is what those runs wrote,
 * which must carry the engine's banner, so a name the engine refused cannot pass for the mechanism
 * going red.
 */
function withEngineMutant(variable, name, fn) {
  const set = { [variable]: name, EESS_BINDING_PATH: mutantLibrary() }
  const before = Object.fromEntries(Object.keys(set).map((k) => [k, process.env[k]]))
  Object.assign(process.env, set)
  try {
    return fn()
  } finally {
    for (const [k, v] of Object.entries(before)) {
      if (v === undefined) delete process.env[k]
      else process.env[k] = v
    }
  }
}
const MD_MUTANTS = 'EESS_MD_NATIVE_SABOTAGE'
const MERMAID_MUTANTS = 'EESS_MERMAID_NATIVE_SABOTAGE'

/**
 * The library of eess's native engines with the non-vacuity rows' engine mutants
 * (`nonvacuity-mutants`, finding 4850), which the library that ships does not hold: built once per
 * run from the Cargo workspace `EESS_NATIVE_WORKSPACE` names, else this repository's `native/` (into `CARGO_TARGET_DIR`, or its
 * `target`), in the `binding-quick` profile (it unwinds, as the loader requires), and copied beside
 * itself as a `.node` file Node loads. Throws when it cannot be built or is not that library, so every
 * row it serves fails by that reason.
 */
let mutantLibraryPath
/** How long that build took: the first row to ask for it waits, and it is no cost of that row's. */
let mutantLibraryMs = 0
function mutantLibrary() {
  if (mutantLibraryPath !== undefined) return mutantLibraryPath
  const started = Date.now()
  // This repository's own `native/` unless the environment names another workspace.
  const workspace = process.env.EESS_NATIVE_WORKSPACE || join(repoRoot, 'native')
  if (!existsSync(join(workspace, 'Cargo.toml'))) {
    throw new Error(
      `the engine mutants are in a library of their own, built from eess's native engines: no Cargo workspace at ${workspace} (EESS_NATIVE_WORKSPACE names another)`,
    )
  }
  const args = [
    'build',
    '-p',
    'eess-seam-node',
    '--features',
    'nonvacuity-mutants',
    '--profile',
    'binding-quick',
  ]
  const built = spawnSync('cargo', [...args, '--message-format', 'json-render-diagnostics'], {
    cwd: workspace,
    encoding: 'utf8',
    maxBuffer: 256 * 1024 * 1024,
  })
  if (built.error || built.status !== 0) {
    throw new Error(
      `cargo ${args.join(' ')} in ${workspace}: exit ${String(built.status)}: ${(built.error?.message ?? built.stderr ?? '').trim().split('\n').slice(-3).join(' | ')}`,
    )
  }
  const library = built.stdout
    .split('\n')
    .flatMap((line) => {
      try {
        const m = JSON.parse(line)
        return m.reason === 'compiler-artifact' &&
          m.target?.name?.replace(/-/g, '_') === 'eess_seam_node'
          ? m.filenames
          : []
      } catch {
        return []
      }
    })
    .find((f) => /\.(so|dylib|dll)$/.test(f))
  if (library === undefined) throw new Error(`cargo ${args.join(' ')} named no library it built`)
  const node = join(dirname(library), 'eess-binding-nonvacuity-mutants.node')
  copyFileSync(library, node)
  const said = spawnSync(
    process.execPath,
    ['-e', 'process.stdout.write(require(process.argv[1]).version())', node],
    { encoding: 'utf8' },
  )
  let version
  try {
    version = JSON.parse(said.stdout)
  } catch {
    version = undefined
  }
  if (version?.mutants !== true) {
    throw new Error(
      `${node} is not the library with the engine mutants: version() ${said.stdout.trim() || said.stderr.trim()}`,
    )
  }
  mutantLibraryPath = node
  mutantLibraryMs = Date.now() - started
  return node
}

/** Whether `out`, a run's output, carries the engine's banner for the mutant `name`. */
const tookMutant = (out, name) => out.includes(`SABOTAGE ON (${name})`)

function withRewrittenFile(path, rewrite, fn) {
  const original = readFileSync(path, 'utf8')
  pendingRestores.set(path, original)
  try {
    const next = rewrite(original)
    // Fail CLOSED on a no-op rewrite. A sabotage whose pattern stopped matching
    // (the file drifted, a table was reformatted) would otherwise run the gate
    // against pristine content, see green, and report the rule as covered — a
    // probe that proves nothing while claiming it does. This is the exact shape
    // the corpus probes exist to catch, so it must not be the harness's own bug.
    if (next === original) {
      throw new Error(
        `non-vacuity: the sabotage of ${path} changed nothing — its pattern no longer ` +
          'matches, so this probe cannot prove the rule fires. Fix the pattern.',
      )
    }
    writeFileSync(path, next)
    return fn()
  } finally {
    writeFileSync(path, original)
    pendingRestores.delete(path)
  }
}

function withMutatedFile(path, injectedLine, fn) {
  return withRewrittenFile(path, (original) => `${injectedLine}\n${original}`, fn)
}

/**
 * Sabotage by REMOVING a real file, run `fn`, and always restore it.
 *
 * Same guarantees as `withRewrittenFile`, and deliberately built on the same
 * `pendingRestores` map: `restoreAllPending()` writes the saved content back, and
 * a write restores a deleted file exactly as it restores a mutated one. An
 * earlier version of plan 0216 left `corpus/proposal-board-missing` unfixtured
 * on the grounds that removing a tracked file was "a bigger blast radius than
 * rewrite-and-restore". It is not — it is the same operation with an empty
 * intermediate state, and the reasoning did not survive being checked.
 */
function withRemovedFile(path, fn) {
  const original = readFileSync(path, 'utf8')
  pendingRestores.set(path, original)
  try {
    rmSync(path, { force: true })
    return fn()
  } finally {
    writeFileSync(path, original)
    pendingRestores.delete(path)
  }
}

// Sweep any leftover probes before doing anything — they must never survive.
rmSync(PROBE_ARCH, { force: true })
rmSync(PROBE_TAG, { force: true })
rmSync(PROBE_BARE_RULES, { force: true })
rmSync(PROBE_BASELINE_OUT, { force: true })
rmSync(PROBE_FIX_TARGET, { force: true })
rmSync(PROBE_MERMAID_RULES, { force: true })
rmSync(PROBE_CATCH, { force: true })
rmSync(PROBE_REGISTRY, { force: true })
rmSync(PROBE_EVAL, { force: true })
rmSync(PROBE_CORPUS_LINK_SITE, { force: true })
rmSync(PROBE_CORPUS_TERMINAL_EXIT, { force: true })
rmSync(PROBE_CORPUS_AGREEMENT, { force: true })
rmSync(PROBE_CORPUS_LINK_REPO, { force: true })
rmSync(PROBE_CORPUS_POINTER, { force: true })
rmSync(PROBE_CORPUS_WORK_ROOT, { force: true })
rmSync(PROBE_CORPUS_BOARD_PROPOSAL, { force: true })
rmSync(PROBE_CORPUS_PROPOSAL_DUP, { force: true })
rmSync(PROBE_CORPUS_PROMOTED, { force: true })
rmSync(PROBE_FENCE_PKG, { force: true })
rmSync(PROBE_FENCE_SCRIPT, { force: true })
rmSync(PROBE_CORPUS_PROPOSAL_UNCITED, { force: true })
rmSync(PROBE_CORPUS_PROPOSAL_FENCED, { force: true })
rmSync(PROBE_CORPUS_RULING_UNPARSEABLE, { force: true })
rmSync(PROBE_CORPUS_PROPOSAL_MATCHED, { force: true })
rmSync(PROBE_CORPUS_PLAN_IMPLEMENTS, { force: true })
rmSync(PROBE_CORPUS_PLAN_IMPLEMENTS_UNPARSEABLE, { force: true })
rmSync(PROBE_CORPUS_PLAN_IMPLEMENTS_UNRESOLVED, { force: true })

// --- Gate: arch (root cross-package rules) ---
function gateArch() {
  const bad = withProbe(
    PROBE_ARCH,
    "import ts from 'typescript'\nexport const k = ts.SyntaxKind.ClassDeclaration\n",
    () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  // ONE violation must carry both the probe file and the rule. Two independent
  // substrings anywhere in the output could come from different findings — an
  // unrelated ADR-002 violation elsewhere would have satisfied the old check
  // (bug 0110).
  const ok = bad.code === 1 && firedOn(bad, 'eess/adr002-no-raw-typescript', '__nonvacuity_probe__')
  return { ok, detail: `bad → exit ${bad.code} (eess/adr002-no-raw-typescript)` }
}

// --- Gate: arch/md-one-link-resolver (plan 0404) ---
// Mutates a real file rather than planting a probe: the rule selects the
// conditions that import resolveLink, and a planted file would not. The bare
// 'path' spelling is the one review measured getting past a ban on 'node:path'
// alone, so it is the spelling this row proves the rule now catches.
function gateArchOneLinkResolver() {
  // Two spellings: 'node:path', the one the rule was first written for, and bare
  // 'path', the one that got past it. A ban narrowed to either alone reddens a probe.
  const probes = ['node:path', 'path'].map((spec) => {
    const bad = withMutatedFile(
      MD_LINK_CONDITION_TARGET,
      `import { posix as __probe } from '${spec}'`,
      () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
    )
    const fired =
      bad.code === 1 && firedOn(bad, 'eess/md-one-link-resolver', 'conditions/resolve.ts')
    return { spec, code: bad.code, fired }
  })
  const ok = probes.every((p) => p.fired)
  const probeNote = probes
    .map((p) => `'${p.spec}' → exit ${p.code}${p.fired ? '' : ' (did not fire)'}`)
    .join(' · ')
  return {
    ok,
    detail: `${probeNote} (eess/md-one-link-resolver on conditions/resolve.ts)`,
  }
}

// --- Gate: arch/md-one-field-reading (plan 0624) ---
// Mutates a real builder rather than planting a probe, as the link-resolver row does. The rule
// reports on the module it guards, naming the importer in its message. The resolver's rule and its
// two probes went with model/field-resolve.ts: the native engine resolves a field (ADR-025), and no
// module of eess-md does.
function gateArchOneFieldReading() {
  // A builder importing the guarded module: the rule must fire on it, naming the importer.
  const bad = withMutatedFile(
    join(repoRoot, 'packages', 'md', 'src', 'builders', 'docs.ts'),
    "import { fieldVerdict as __probeB } from '../model/field-verdict.js'",
    () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  const names = (ruleId) =>
    violationsOf(bad).some(
      (v) => v?.ruleId === ruleId && String(v?.message ?? '').includes('builders/docs.ts'),
    )
  const verdict =
    firedOn(bad, 'eess/md-one-field-verdict', 'field-verdict.ts') &&
    names('eess/md-one-field-verdict')
  // The verdict's orphan: its one importer, the root, points elsewhere, so field-verdict.ts has none,
  // which `onlyBeImportedVia` alone would pass; the verdict rule's `beImported()` must red it.
  const src = join(repoRoot, 'packages', 'md', 'src')
  const verdictOrphan = withRewrittenFiles(
    [join(src, 'index.ts')],
    (original) => original.replace("field-verdict.js'", "field-verdict-orphan-probe.js'"),
    () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  const verdictOrphaned =
    verdictOrphan.code === 1 &&
    firedOn(verdictOrphan, 'eess/md-one-field-verdict', 'field-verdict.ts')
  return {
    ok: bad.code === 1 && verdict && verdictOrphaned,
    detail:
      `builders/docs.ts importing field-verdict.ts → exit ${bad.code} · ` +
      `eess/md-one-field-verdict ${verdict ? 'fired, naming the importer' : 'did not fire'} · ` +
      `field-verdict.ts orphaned → exit ${verdictOrphan.code}${verdictOrphaned ? '' : ' (did not fire)'}`,
  }
}

// --- Gate: arch/md-layers-point-down (PR #252's architect review) ---
// Mutates real files: an upward import planted in a predicate module and in a model module must
// each red the rule on that file.
function gateArchMdLayersPointDown() {
  const probes = [
    [
      join(repoRoot, 'packages', 'md', 'src', 'predicates', 'document.ts'),
      'predicates/document.ts',
      "import { haveTable as __probe } from '../conditions/structure.js'",
    ],
    [
      join(repoRoot, 'packages', 'md', 'src', 'model', 'document.ts'),
      'model/document.ts',
      "import { docs as __probe } from '../builders/docs.js'",
    ],
  ].map(([file, name, line]) => {
    const bad = withMutatedFile(file, line, () =>
      sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
    )
    return {
      name,
      code: bad.code,
      fired: bad.code === 1 && firedOn(bad, 'eess/md-layers-point-down', name),
    }
  })
  const ok = probes.every((p) => p.fired)
  return {
    ok,
    detail: probes
      .map(
        (p) =>
          `${p.name} → exit ${p.code}${p.fired ? ' (eess/md-layers-point-down)' : ' (did not fire)'}`,
      )
      .join(' · '),
  }
}

// --- Gate: arch/md-rules-import-only-the-root (ADR-022 clause 3) ---
// Mutates the real presets: the rule selects packages/md/src/rules/**, and the edge it judges is an
// import a preset makes. Three probes: an internal import planted in adr.ts must red the allowlist
// naming that module; a second edge planted in ledger.ts must red it too, so an exclusion widened
// past its own module reddens this row (PR #246's review measured that the first two stay green
// then); and ledger.ts dropping its excluded edge to native-functions.ts (the exclusion left
// behind) must red it for the exclusion, which matches nothing then (ADR-028 clause 6). The three model
// edges the debt once held are paid (ADR-025): label.ts is deleted, so the adr.ts probe imports
// prose.ts.
function gateArchMdRulesRootOnly() {
  const bad = withMutatedFile(
    MD_RULES_ADR_TARGET,
    "import { proseText as __probe } from '../model/prose.js'",
    () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  const allowlistFired =
    bad.code === 1 &&
    firedNamingPayload(bad, 'md/rules-import-only-the-root', 'rules/adr.ts', 'model/prose.ts')
  const fourth = withMutatedFile(
    MD_RULES_LEDGER_TARGET,
    "import { fields as __probe } from '../model/fields.js'",
    () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  const fourthFired =
    fourth.code === 1 &&
    firedNamingPayload(
      fourth,
      'md/rules-import-only-the-root',
      'rules/ledger.ts',
      'model/fields.ts',
    )
  const paid = withRewrittenFile(
    MD_RULES_LEDGER_TARGET,
    (original) => original.replace(/^import \{[^}]*\} from '\.\.\/native-functions\.js'\n/m, ''),
    () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  const leftOverFired =
    paid.code === 1 &&
    firedNamingPayload(
      paid,
      'md/rules-import-only-the-root',
      'arch.rules.ts',
      'This exclusion excludes nothing: ',
    )
  return {
    ok: allowlistFired && fourthFired && leftOverFired,
    detail:
      `adr.ts imports model/prose.ts → exit ${bad.code}${allowlistFired ? '' : ' (did not fire)'} · ` +
      `ledger.ts imports model/fields.ts → exit ${fourth.code}${fourthFired ? '' : ' (did not fire)'} · ` +
      `ledger.ts drops native-functions.ts → exit ${paid.code}${leftOverFired ? '' : ' (its exclusion did not fire)'}`,
  }
}

// --- Gate: arch/one-code-block-tag-comparison (bug 0426, ADR-019 C3) ---
// One probe per spelling the rule claims, each caught by that spelling's branch alone, so deleting
// any one branch reddens this row: the method probe has no equality around it, because one inside
// `=== 'mermaid'` is caught by the equality branch too (PR #222's review). And one probe it must stay
// quiet on, exiting 0, so widening it to every mention of `.lang` reddens it too.
function gateArchOneTagComparison() {
  const head = 'export function probe(b: { lang: string | null }): boolean {\n'
  const spellings = {
    equality: `${head}  return b.lang === 'mermaid'\n}\n`,
    method: `${head}  return b.lang?.startsWith('mermaid') ?? false\n}\n`,
    switch: `${head}  switch (b.lang) {\n    case 'mermaid':\n      return true\n  }\n  return false\n}\n`,
  }
  const run = (body) =>
    withProbe(PROBE_TAG, body, () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']))
  const probes = Object.entries(spellings).map(([name, body]) => {
    const bad = run(body)
    const fired =
      bad.code === 1 &&
      firedOn(bad, 'eess/one-code-block-tag-comparison', '__nonvacuity_probe_tag__')
    return { name, code: bad.code, fired }
  })
  const quiet = run(`${head}  return b.lang === null\n}\n`)
  const quietOk =
    quiet.code === 0 &&
    !firedOn(quiet, 'eess/one-code-block-tag-comparison', '__nonvacuity_probe_tag__')
  const ok = probes.every((p) => p.fired) && quietOk
  const probeNote = probes
    .map((p) => `${p.name} → exit ${p.code}${p.fired ? '' : ' (did not fire)'}`)
    .join(' · ')
  return {
    ok,
    detail: `${probeNote} · \`.lang === null\` → ${quietOk ? 'quiet' : `exit ${quiet.code}, not quiet`}`,
  }
}

// --- Gate: arch/md-one-html-attribute-reader (plan 0580 D10) ---
// One probe file, one run: a literal per alternative the matcher claims (`href`, `src`, `<a`, `<\/a`),
// each on its own line, and a quiet literal after them. The rule must fire on exactly lines 1 to 4, so
// dropping an alternative reddens the row, and widening the matcher to every literal reddens it too.
function gateArchOneHtmlAttributeReader() {
  const RULE = 'md/one-html-attribute-reader'
  const body = [
    'export const a = /href/',
    'export const b = /src=/',
    'export const c = /<a /',
    'export const d = /<\\/a>/',
    'export const q = /lang/',
    '',
  ].join('\n')
  const bad = withProbe(PROBE_TAG, body, () =>
    sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json']),
  )
  const fired = firedOn(bad, RULE, '__nonvacuity_probe_tag__')
  const lines = violationsOf(bad)
    .filter((v) => v?.ruleId === RULE && String(v?.file ?? '').includes('__nonvacuity_probe_tag__'))
    .map((v) => Number(v?.line))
    .sort((x, y) => x - y)
  const ok = bad.code === 1 && fired && lines.join(',') === '1,2,3,4'
  return {
    ok,
    detail: `exit ${bad.code}; fired on lines ${lines.join(',') || 'none'} (want 1,2,3,4)`,
  }
}

// --- Gates: the document-shape examples (plan 0458) ---
//
// Rows over the arch rules that keep `examples/md/` built from eess-md's public blocks, one probe per
// spelling each rule claims, every probe required to red with THAT rule's id on the probe's own file.
// And one quiet probe, built only from `docs()` and `corpus()`, that every rule must leave alone, so
// widening a rule to everything reddens a row too.
const PROBE_EXAMPLE = join(repoRoot, 'examples', 'md', '__nonvacuity_probe_examples__.test.ts')
const EXAMPLES_FIXTURE_HELPER = join(repoRoot, 'examples', 'md', 'fixture.ts')
const EXAMPLE_RULES = [
  'eess/examples-md-public-blocks-only',
  'eess/examples-md-uses-a-block',
  'eess/examples-md-no-hand-built-rules',
  'eess/examples-md-no-rule-constructors',
]
const archJson = () => sh(EESS_TS, ['check', 'arch.rules.ts', '--format', 'json'])

function gateExamplesMdRule(ruleId, spellings) {
  const probes = Object.entries(spellings).map(([name, body]) => {
    const bad = withProbe(PROBE_EXAMPLE, body, archJson)
    return {
      name,
      code: bad.code,
      fired: bad.code === 1 && firedOn(bad, ruleId, '__nonvacuity_probe_examples__'),
    }
  })
  const quiet = withProbe(
    PROBE_EXAMPLE,
    "import { corpus, docs } from '@nielspeter/eess-md'\n" +
      "export const rule = () => docs(corpus({ roots: ['**/*.md'] })).should().haveSection('X')\n",
    archJson,
  )
  const quietOk =
    quiet.code === 0 &&
    EXAMPLE_RULES.every((id) => !firedOn(quiet, id, '__nonvacuity_probe_examples__'))
  const missed = probes.filter((p) => !p.fired)
  return {
    ok: missed.length === 0 && quietOk,
    detail:
      `${String(probes.length - missed.length)} of ${String(probes.length)} spellings fired` +
      (missed.length > 0
        ? ` (missed: ${missed.map((p) => `${p.name} → exit ${p.code}`).join(', ')})`
        : '') +
      ` · a docs()/corpus() probe → ${quietOk ? 'quiet' : `exit ${quiet.code}, not quiet`}`,
  }
}

function gateExamplesMdPublicBlocksOnly() {
  const result = gateExamplesMdRule('eess/examples-md-public-blocks-only', {
    'definePredicate from the kernel':
      "import { definePredicate } from '@nielspeter/eess'\nexport const x = definePredicate\n",
    'the kernel internal':
      "import { isRecord } from '@nielspeter/eess/internal'\nexport const x = isRecord\n",
    'eess-md internal':
      "import { proseText } from '@nielspeter/eess-md/internal'\nexport const x = proseText\n",
    'a preset subpath':
      "import { honestyAtClose } from '@nielspeter/eess-md/rules/ledger'\nexport const x = honestyAtClose\n",
    'package source':
      "import { collectTaskItems } from '../../packages/md/src/model/task-items.js'\nexport const x = collectTaskItems\n",
    'node:fs in an example':
      "import { readFileSync } from 'node:fs'\nexport const x = readFileSync\n",
  })
  // The helper's half, measured on the real helper and restored afterwards: `node:fs/promises` is
  // allowed there (`node:{*,*/*}`), and anything outside `node:` is not. The rule selects the helper
  // by its path, so no probe file can stand in for it; `withRewrittenFile` restores it, and records
  // the original in `pendingRestores` for a killed run.
  const onHelper = (prefix) =>
    withRewrittenFile(EXAMPLES_FIXTURE_HELPER, (src) => `${prefix}\n${src}`, archJson)
  const allowed = onHelper("import 'node:fs/promises'")
  const helperQuiet =
    allowed.code === 0 && !firedOn(allowed, 'eess/examples-md-public-blocks-only', 'fixture.ts')
  const refused = onHelper("import '@nielspeter/eess/internal'")
  const helperRed =
    refused.code === 1 && firedOn(refused, 'eess/examples-md-public-blocks-only', 'fixture.ts')
  return {
    ok: result.ok && helperQuiet && helperRed,
    detail:
      `${result.detail} · the helper importing node:fs/promises → ${helperQuiet ? 'quiet' : `exit ${allowed.code}`}` +
      ` · the helper importing the kernel internal → ${helperRed ? 'red' : `exit ${refused.code}, did not fire`}`,
  }
}

function gateExamplesMdUsesABlock() {
  return gateExamplesMdRule('eess/examples-md-uses-a-block', {
    'only vitest':
      "import { expect } from 'vitest'\nexport const check = (ok: boolean) => expect(ok).toBe(true)\n",
    'a type-only eess-md import':
      "import type { ArchViolation } from '@nielspeter/eess-md'\nexport const check = (v: ArchViolation[]) => v.length\n",
  })
}

function gateExamplesMdNoHandBuiltRules() {
  return gateExamplesMdRule('eess/examples-md-no-hand-built-rules', {
    'a test member': "export const p = { description: 'x', test: () => true }\n",
    'a shorthand member': 'const test = () => true\nexport const p = { test }\n',
    'a quoted key': "export const p = { 'test': () => true }\n",
    'a template key': 'export const p = { [`evaluate`]: () => [] }\n',
    'a computed key': "export const p = { ['evaluate']: () => [] }\n",
    'a getter': 'export const p = { get test() { return () => true } }\n',
    'a setter': 'export const p = { set evaluate(v: unknown) { void v } }\n',
    'an async method': 'export const p = { async test() { return true } }\n',
    'a generator method': 'export const p = { *evaluate() { yield 1 } }\n',
    'an assignment': 'const p: Record<string, unknown> = {}\np.evaluate = () => []\nexport { p }\n',
    'a bracket assignment':
      "const p: Record<string, unknown> = {}\np['test'] = () => true\nexport { p }\n",
    'a nullish assignment':
      'const p: Record<string, unknown> = {}\np.test ??= () => true\nexport { p }\n',
    'an or-assignment':
      'const p: Record<string, unknown> = {}\np.test ||= () => true\nexport { p }\n',
    'an and-assignment':
      'const p: Record<string, unknown> = {}\np.evaluate &&= () => []\nexport { p }\n',
    'a class':
      "import { docs } from '@nielspeter/eess-md'\nexport class P { run() { return docs } }\n",
    'a class expression': 'export const P = class { run() { return 1 } }\n',
    'a dynamic import': "export const m = () => import('@nielspeter/eess/internal')\n",
  })
}

function gateExamplesMdNoRuleConstructors() {
  return gateExamplesMdRule('eess/examples-md-no-rule-constructors', {
    'definePredicate with no import':
      'declare const definePredicate: unknown\nexport const x = definePredicate\n',
    defineCondition: 'declare const defineCondition: unknown\nexport const x = defineCondition\n',
    createRequire: 'declare const createRequire: unknown\nexport const x = createRequire\n',
    collectResult:
      "import { collectResult } from '@nielspeter/eess-md'\nexport const x = collectResult\n",
    mergeCollectResults:
      "import { mergeCollectResults } from '@nielspeter/eess-md'\nexport const x = mergeCollectResults\n",
    finishPreset:
      "import { finishPreset } from '@nielspeter/eess-md'\nexport const x = finishPreset\n",
    dispatchRule:
      "import { dispatchRule } from '@nielspeter/eess-md'\nexport const x = dispatchRule\n",
    'a banned name as a string key':
      "import * as md from '@nielspeter/eess-md'\nexport const x = md['collectResult']\n",
    'vi.importActual':
      "import { vi } from 'vitest'\nexport const x = () => vi.importActual('@nielspeter/eess/internal')\n",
    'process.getBuiltinModule': "export const x = process.getBuiltinModule('node:fs')\n",
    'vi.importMock':
      "import { vi } from 'vitest'\nexport const x = () => vi.importMock('node:fs')\n",
    'process.binding':
      "export const x = (process as unknown as { binding(n: string): unknown }).binding('fs')\n",
    'process.dlopen': 'export const x = process.dlopen\n',
  })
}

/** Every file under `dir`, recursively. */
function filesUnder(dir) {
  let out = []
  let entries
  try {
    entries = readdirSync(dir, { withFileTypes: true })
  } catch {
    return out
  }
  for (const e of entries) {
    const path = join(dir, e.name)
    out = e.isDirectory() ? out.concat(filesUnder(path)) : out.concat([path])
  }
  return out
}

/**
 * The test files of `examples/md/`, a probe's left out. Sorted: the parts of the load-bearing check may
 * run on different machines, and together must be every example once.
 */
const exampleTests = (keep = (f) => !f.startsWith('__nonvacuity_probe')) =>
  readdirSync(join(repoRoot, 'examples', 'md'))
    .filter((f) => f.endsWith('.test.ts') && keep(f))
    .sort()

/**
 * The load-bearing check (plan 0458): every example's fixtures carry its tests. It discovers each
 * `examples/md/<name>.test.ts` and its `violating-*` folders, then runs that file `1 + 2N` times for
 * N judgements, reading each test's outcome by title from vitest's JSON report, never the exit code:
 * unswapped all pass; `violating-<j>=clean` fails every `violating-<j>:` test and passes the rest;
 * `clean=violating-<j>` fails at least one `clean:` test and passes every `violating-*:` test. Every
 * run must report the same titles, or a swap that broke collection would pass on nothing.
 *
 * `only` restricts the run to one example, for the rows that prove this check can fail. `part` takes
 * every LOAD_BEARING_PARTS-th example, starting at the `part`-th. `proven` names the examples whose
 * every judgement held both ways: what a part ran and found, never what it was to take.
 */
function examplesMdLoadBearing({ only, part } = {}) {
  const started = Date.now()
  const dir = join(repoRoot, 'examples', 'md')
  const every = only === undefined ? exampleTests() : exampleTests((f) => f === `${only}.test.ts`)
  const top = part === undefined ? every : selectShard(every, part, LOAD_BEARING_PARTS)
  const findings = []
  // A test file below the top level runs nowhere the contract expects and is proven by nothing.
  for (const path of filesUnder(dir)) {
    const rel = path.slice(dir.length + 1)
    if (!rel.endsWith('.test.ts') || !rel.includes('/') || rel.startsWith('fixtures/')) continue
    if (only === undefined ? rel.startsWith('__nonvacuity_probe') : !rel.startsWith(only)) continue
    findings.push(
      `${rel}: an example below the top level of examples/md/ — move it to examples/md/<name>.test.ts`,
    )
  }
  if (top.length === 0 && findings.length === 0) {
    return {
      ok: false,
      findings: ['examples/md holds no example — nothing is proven'],
      detail: 'no example',
      proven: [],
    }
  }
  const vitest = join(repoRoot, 'node_modules', '.bin', 'vitest')
  const tmp = mkdtempSync(join(tmpdir(), 'eess-examples-md-'))
  const report = join(tmp, 'report.json')
  const outcomes = (file, swap) => {
    if (swap === undefined) delete process.env.EESS_EXAMPLE_SWAP
    else process.env.EESS_EXAMPLE_SWAP = swap
    try {
      sh(vitest, [
        'run',
        '--root',
        'examples',
        `md/${file}`,
        '--reporter=json',
        `--outputFile=${report}`,
      ])
    } finally {
      delete process.env.EESS_EXAMPLE_SWAP
    }
    let parsed
    try {
      parsed = JSON.parse(readFileSync(report, 'utf8'))
    } catch {
      return undefined
    }
    rmSync(report, { force: true })
    const results = (parsed.testResults ?? []).flatMap((t) => t.assertionResults ?? [])
    return results.map((r) => [r.title, r.status === 'passed'])
  }
  let discovered = 0
  let swapped = 0
  const proven = []
  try {
    for (const file of top) {
      const found = findings.length
      const name = file.replace(/\.test\.ts$/, '')
      const fx = join(dir, 'fixtures', name)
      let folders = []
      try {
        folders = readdirSync(fx)
      } catch {
        folders = []
      }
      const hasFiles = (f) => filesUnder(join(fx, f)).length > 0
      if (!folders.includes('clean') || !hasFiles('clean'))
        findings.push(`${name}: no clean/ with files`)
      const judgements = folders.filter((f) => f.startsWith('violating-'))
      if (judgements.length === 0) findings.push(`${name}: no violating-*/ folder`)
      for (const j of judgements) if (!hasFiles(j)) findings.push(`${name}: ${j}/ holds no file`)
      const base = outcomes(file)
      if (base === undefined || base.length === 0) {
        findings.push(`${name}: vitest produced no test results (a syntax error or a thrown load?)`)
        continue
      }
      const titles = base.map(([t]) => t)
      const dupes = titles.filter((t, i) => titles.indexOf(t) !== i)
      for (const t of new Set(dupes)) findings.push(`${name}: the title "${t}" is used twice`)
      if (!titles.some((t) => t.startsWith('clean:'))) findings.push(`${name}: no clean: test`)
      for (const t of titles) {
        if (/^violating-/i.test(t) && !/^violating-[a-z0-9-]+:/.test(t)) {
          findings.push(`${name}: "${t}" is not violating-<kebab-case-judgement>:`)
        }
        const m = /^(violating-[a-z0-9-]+):/.exec(t)
        if (m && !judgements.includes(m[1]))
          findings.push(`${name}: test "${t}" has no ${m[1]}/ folder`)
      }
      for (const j of judgements) {
        if (!titles.some((t) => t.startsWith(`${j}:`)))
          findings.push(`${name}: ${j}/ has no ${j}: test`)
      }
      for (const [t, ok] of base) if (!ok) findings.push(`${name}: "${t}" fails unswapped`)
      const sameTitles = (run) =>
        run !== undefined && run.length === base.length && run.every(([t], i) => t === titles[i])
      for (const j of judgements) {
        if (!titles.some((t) => t.startsWith(`${j}:`))) continue
        discovered += 1
        const forward = outcomes(file, `${j}=clean`)
        const reverse = outcomes(file, `clean=${j}`)
        if (!sameTitles(forward) || !sameTitles(reverse)) {
          findings.push(
            `${name}: ${j}: a swapped run reported different tests than the unswapped one`,
          )
          continue
        }
        const forwardOk = forward.every(([t, ok]) => (t.startsWith(`${j}:`) ? !ok : ok))
        const reverseOk =
          reverse.some(([t, ok]) => t.startsWith('clean:') && !ok) &&
          reverse.every(([t, ok]) => (t.startsWith('violating-') ? ok : true))
        if (!forwardOk) {
          const stillPassing = forward
            .filter(([t, ok]) => t.startsWith(`${j}:`) && ok)
            .map(([t]) => t)
          const broken = forward.filter(([t, ok]) => !t.startsWith(`${j}:`) && !ok).map(([t]) => t)
          if (stillPassing.length > 0) {
            findings.push(
              `${name}: ${j}: with clean/ in place of ${j}/, "${stillPassing.join('", "')}" still passes`,
            )
          }
          if (broken.length > 0) {
            findings.push(
              `${name}: ${j}: swapping ${j}/ out broke "${broken.join('", "')}", which should not read it`,
            )
          }
        }
        if (!reverseOk)
          findings.push(`${name}: ${j}: with ${j}/ in place of clean/, no clean: test fails`)
        if (forwardOk && reverseOk) swapped += 1
      }
      if (findings.length === found) proven.push(file)
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
  const ok = findings.length === 0 && swapped === discovered && discovered > 0
  return {
    ok,
    findings,
    proven,
    detail:
      `${String(top.length)} of ${String(every.length)} example(s), ${String(swapped)} of ${String(discovered)} judgement(s) proven load-bearing both ways (${String(Date.now() - started)} ms)` +
      (findings.length > 0 ? ` · ${findings.join(' · ')}` : ''),
  }
}

/**
 * Plan 0550, Phase 4: the mention fix's exactly-one test, rewritten to at-least-one in the BUILT
 * `be-linked.js`, must turn the example's two-sources test red. The example loads `dist`; the unit
 * tests load `src` and cannot see the rewrite. The load-bearing check above swaps folders, so it
 * proves a finding and never a fix: this row is the one that proves a collision carries no fix.
 */
function gateMentionFixExactlyOne() {
  const started = Date.now()
  const mutant = 'mention-fix-at-least-one'
  let said = ''
  const title = 'violating-two-sources: a key two sources hold is refused, both named'
  const vitest = join(repoRoot, 'node_modules', '.bin', 'vitest')
  const tmp = mkdtempSync(join(tmpdir(), 'eess-mention-fix-'))
  const report = join(tmp, 'report.json')
  const status = () => {
    said = sh(vitest, [
      'run',
      '--root',
      'examples',
      'md/a-plain-mention-is-fixed.test.ts',
      '--reporter=json',
      `--outputFile=${report}`,
    ]).out
    try {
      const parsed = JSON.parse(readFileSync(report, 'utf8'))
      const results = (parsed.testResults ?? []).flatMap((t) => t.assertionResults ?? [])
      return results.find((r) => r.title === title)?.status ?? 'missing'
    } catch {
      return 'no report'
    } finally {
      rmSync(report, { force: true })
    }
  }
  try {
    const before = status()
    if (before !== 'passed') {
      return {
        ok: false,
        detail: `unsabotaged, "${title}" is ${before}, so the row proves nothing`,
      }
    }
    const after = withEngineMutant(MD_MUTANTS, mutant, status)
    const took = tookMutant(said, mutant)
    return {
      ok: after === 'failed' && took,
      detail: `exactly-one rewritten to at-least-one in the engine (${mutant}${took ? '' : ', which the engine did not take'}): "${title}" is ${after} (${String(Date.now() - started)} ms)`,
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
}

/**
 * Plan 0648: one row per mechanism of `appearInTheCitedFile` and of plan 0647's reading. Each
 * makes its edit in the engine by name (`withEngineMutant`), and reads two tests of
 * `examples/md/a-named-code-reference-appears-in-the-cited-file.test.ts` by title from vitest's
 * JSON report, never the exit code: the target must go from passed to failed, and the control, a
 * `refuses:` test that reads the same modules, must stay passed, so a sabotage that broke loading
 * proves nothing (the trap recorded at the `.asSeverity('warn')` row).
 */
function gateCodeReference({ mutant, title, what, alsoControls = [] }) {
  const started = Date.now()
  let said = ''
  // The refusal proves the modules load; `alsoControls` (the `clean:` test, where the sabotage
  // leaves it green) proves the condition still runs, so a sabotage that only makes it throw
  // cannot pass for the mechanism going red (plan 0648's build review).
  const controls = [
    'refuses: a reading without keepBackticks, when the rule is built',
    ...alsoControls,
  ]
  const vitest = join(repoRoot, 'node_modules', '.bin', 'vitest')
  const tmp = mkdtempSync(join(tmpdir(), 'eess-code-reference-'))
  const report = join(tmp, 'report.json')
  const statuses = () => {
    said = sh(vitest, [
      'run',
      '--root',
      'examples',
      'md/a-named-code-reference-appears-in-the-cited-file.test.ts',
      '--reporter=json',
      `--outputFile=${report}`,
    ]).out
    try {
      const parsed = JSON.parse(readFileSync(report, 'utf8'))
      const results = (parsed.testResults ?? []).flatMap((t) => t.assertionResults ?? [])
      const of = (t) => results.find((r) => r.title === t)?.status ?? 'missing'
      const failing = controls.filter((t) => of(t) !== 'passed')
      return {
        target: of(title),
        control: failing.length === 0 ? 'passed' : `${failing.join('; ')} not passed`,
      }
    } catch {
      return { target: 'no report', control: 'no report' }
    } finally {
      rmSync(report, { force: true })
    }
  }
  try {
    const before = statuses()
    if (before.target !== 'passed' || before.control !== 'passed') {
      return {
        ok: false,
        detail: `unsabotaged, "${title}" is ${before.target} and the control is ${before.control}, so the row proves nothing`,
      }
    }
    const after = withEngineMutant(MD_MUTANTS, mutant, statuses)
    const took = tookMutant(said, mutant)
    return {
      ok: after.target === 'failed' && after.control === 'passed' && took,
      detail: `${what} in the engine (${mutant}${took ? '' : ', which the engine did not take'}): "${title}" is ${after.target}, the control is ${after.control} (${String(Date.now() - started)} ms)`,
    }
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
}

const gateARenamedReferenceIsRed = () =>
  gateCodeReference({
    mutant: 'cited-token-always',
    title: 'violating-renamed: a name the cited file no longer holds is red, with four remedies',
    what: 'the token check made always true',
    alsoControls: [
      'clean: every named reference names code its file holds, a dotted one by its last segment',
    ],
  })

const gateAnEmptyNameIsNotJudged = () =>
  gateCodeReference({
    mutant: 'name-rule-removed',
    title: 'violating-empty-name: a name with nothing after its last dot is reported, never passed',
    what: 'the name rule removed',
    alsoControls: [
      'clean: every named reference names code its file holds, a dotted one by its last segment',
    ],
  })

const gateKeepBackticksIsRead = () =>
  gateCodeReference({
    mutant: 'keep-backticks-ignored',
    title:
      'clean: every named reference names code its file holds, a dotted one by its last segment',
    what: "the reading's opt-in ignored",
  })

const gateCodeGroupsExcludeAForgedSpan = () =>
  gateCodeReference({
    mutant: 'code-groups-every',
    title: 'violating-forged-name: a name dressed in escaped backticks is reported, not judged',
    what: 'codeGroups made to list every captured group',
    alsoControls: [
      'clean: every named reference names code its file holds, a dotted one by its last segment',
    ],
  })

/**
 * The check above, as rows of its own share of the examples (bug 0552). As one row it was the dearest
 * of the list by far, and grew with every example, so whichever shard held it ran longest. Consecutive
 * rows go to different shards, and an example added later joins a part without anything being listed.
 *
 * What one row could not lose, four can: with the same part in each, every row would be green over the
 * same few examples. So each says which it proved, and `unevenlyProven` holds them against the folder,
 * in the merge of the shards and at the end of an unsharded run.
 */
const LOAD_BEARING_PARTS = 4
const PROVEN_EXAMPLES = []
const LOAD_BEARING_ROWS = Array.from({ length: LOAD_BEARING_PARTS }, (_, k) => [
  `examples/md-fixtures-are-load-bearing (${k + 1} of ${LOAD_BEARING_PARTS})`,
  () => {
    const { ok, detail, proven } = examplesMdLoadBearing({ part: k + 1 })
    PROVEN_EXAMPLES.push(...proven)
    return { ok, detail }
  },
])

/**
 * The load-bearing check must be able to fail. Each row plants a probe example, runs the check on it
 * alone, and requires a finding naming the probe. Probes carry the `__nonvacuity_probe` prefix, so a
 * killed run's leftover is named by `check:integrity`.
 */
const LB_PROBE = '__nonvacuity_probe_examples_lb__'
const LB_TEST = join(repoRoot, 'examples', 'md', `${LB_PROBE}.test.ts`)
const LB_FIXTURES = join(repoRoot, 'examples', 'md', 'fixtures', LB_PROBE)
const LB_GUIDE_OK = '# G\n\n## Prerequisites\n\nNone.\n'
const LB_GUIDE_BAD = '# G\n\nNo section.\n'
const lbExample = (tests) =>
  "import { corpus, docs } from '@nielspeter/eess-md'\n" +
  "import { describe, expect, it } from 'vitest'\n" +
  "import { fixture } from './fixture.js'\n" +
  `const NAME = '${LB_PROBE}'\n` +
  "const rule = (cwd: string) => docs(corpus({ cwd, roots: ['**/*.md'] })).that().resideInFolder('guides/**').should().haveSection('Prerequisites')\n" +
  `describe('probe', () => {\n${tests}\n})\n`

function withLbProbe(folders, tests, fn) {
  try {
    return withProbeDir(LB_FIXTURES, LB_TEST, lbExample(tests), () => {
      for (const [folder, text] of Object.entries(folders)) {
        mkdirSync(join(LB_FIXTURES, folder, 'guides'), { recursive: true })
        writeFileSync(join(LB_FIXTURES, folder, 'guides', 'g.md'), text)
      }
      return fn()
    })
  } finally {
    // The test file sits beside the fixture directory, so `withProbeDir` does not remove it.
    rmSync(LB_TEST, { force: true })
  }
}

const LB_CLEAN =
  "  it('clean: ok', () => { expect(rule(fixture(NAME, 'clean')).violations()).toHaveLength(0) })"
const lbViolating = (title, folder) =>
  `  it('${title}: reported', () => { expect(rule(fixture(NAME, '${folder}')).violations()).toHaveLength(1) })`

function gateExamplesMdLoadBearingRedsOnCrossRead() {
  // Two judgements; the second's test reads the first's folder, so swapping its own out changes nothing.
  const r = withLbProbe(
    { clean: LB_GUIDE_OK, 'violating-a': LB_GUIDE_BAD, 'violating-b': LB_GUIDE_BAD },
    [
      LB_CLEAN,
      lbViolating('violating-a', 'violating-a'),
      lbViolating('violating-b', 'violating-a'),
    ].join('\n'),
    () => examplesMdLoadBearing({ only: LB_PROBE }),
  )
  const named = r.findings.some(
    (f) => f.includes(LB_PROBE) && f.includes('violating-b') && f.includes('still passes'),
  )
  return {
    ok: !r.ok && named,
    detail: `a test reading another judgement's folder → ${named ? 'named' : `not named (${r.detail})`}`,
  }
}

function gateExamplesMdLoadBearingRedsOnAWeakClean() {
  // A clean: test whose assertion cannot fail: only the reverse swap catches it.
  const weakClean =
    "  it('clean: ok', () => { expect(rule(fixture(NAME, 'clean')).violations().length).toBeGreaterThanOrEqual(0) })"
  const r = withLbProbe(
    { clean: LB_GUIDE_OK, 'violating-a': LB_GUIDE_BAD },
    [weakClean, lbViolating('violating-a', 'violating-a')].join('\n'),
    () => examplesMdLoadBearing({ only: LB_PROBE }),
  )
  const named = r.findings.some((f) => f.includes('in place of clean/, no clean: test fails'))
  return {
    ok: !r.ok && named,
    detail: `a clean: test that cannot fail → ${named ? 'named' : `not named (${r.detail})`}`,
  }
}

function gateExamplesMdLoadBearingRedsOnOrphanFolder() {
  const r = withLbProbe(
    { clean: LB_GUIDE_OK, 'violating-a': LB_GUIDE_BAD, 'violating-orphan': LB_GUIDE_BAD },
    [LB_CLEAN, lbViolating('violating-a', 'violating-a')].join('\n'),
    () => examplesMdLoadBearing({ only: LB_PROBE }),
  )
  const named = r.findings.some((f) =>
    f.includes('violating-orphan/ has no violating-orphan: test'),
  )
  return {
    ok: !r.ok && named,
    detail: `a violating folder with no test → ${named ? 'named' : `not named (${r.detail})`}`,
  }
}

function gateExamplesMdLoadBearingNamesAFailingCleanTest() {
  // Plan 0456: a clean: test that fails as written is named. The probe is the case that needs it, a
  // `notExist()` example whose clean/ holds no element and whose population assertion fails. The
  // gate does not check that an example HAS a population assertion: that is review-held (plan 0458).
  const example =
    "import { corpus, taskItems } from '@nielspeter/eess-md'\n" +
    "import { describe, expect, it } from 'vitest'\n" +
    "import { fixture } from './fixture.js'\n" +
    `const NAME = '${LB_PROBE}'\n` +
    "const boxes = (cwd: string) => taskItems(corpus({ cwd, roots: ['**/*.md'] }))\n" +
    'const rule = (cwd: string) => boxes(cwd).that().areOpen().should().notExist()\n' +
    "describe('probe', () => {\n" +
    "  it('clean: no open box', () => {\n" +
    "    expect(rule(fixture(NAME, 'clean')).violations()).toHaveLength(0)\n" +
    "    const all = boxes(fixture(NAME, 'clean')).select({ label: 'box', identify: (t) => ({ name: t.text }) })\n" +
    '    expect(all.elements.length).toBeGreaterThan(0)\n' +
    '  })\n' +
    "  it('violating-open: reported', () => { expect(rule(fixture(NAME, 'violating-open')).violations()).toHaveLength(1) })\n" +
    '})\n'
  const r = withProbeDir(LB_FIXTURES, LB_TEST, example, () => {
    const pages = { clean: '# G\n\nNo boxes here.\n', 'violating-open': '# G\n\n- [ ] open\n' }
    try {
      for (const [folder, text] of Object.entries(pages)) {
        mkdirSync(join(LB_FIXTURES, folder), { recursive: true })
        writeFileSync(join(LB_FIXTURES, folder, 'g.md'), text)
      }
      return examplesMdLoadBearing({ only: LB_PROBE })
    } finally {
      rmSync(LB_TEST, { force: true })
    }
  })
  const named = r.findings.some(
    (f) => f.includes(LB_PROBE) && f.includes('"clean: no open box" fails unswapped'),
  )
  return {
    ok: !r.ok && named,
    detail: `a clean: test failing unswapped (an empty population) → ${named ? 'named' : `not named (${r.detail})`}`,
  }
}

function gateExamplesMdLoadBearingRedsOnNested() {
  const nestedDir = join(repoRoot, 'examples', 'md', LB_PROBE)
  const r = withProbeDir(
    nestedDir,
    join(nestedDir, 'nested.test.ts'),
    "import { it } from 'vitest'\nit('clean: x', () => {})\n",
    () => examplesMdLoadBearing({ only: LB_PROBE }),
  )
  const named = r.findings.some((f) => f.includes('below the top level'))
  return {
    ok: !r.ok && named,
    detail: `an example below the top level → ${named ? 'named' : `not named (${r.detail})`}`,
  }
}

/**
 * Bug 0287: the check that stops a fifth copy of the fence regex. One row per root it walks, because
 * the four copies lived in two of them — two packages and a gate script — and a root dropped from its
 * list takes everything under it out of the population silently.
 *
 * Runs `npm run check:arch`, not the check directly: unwiring it from that script is the other way the
 * guard stops guarding.
 */
function gateFenceReader(probe, where) {
  // Assembled, not written out: spelled literally, this line would be the fifth copy the row exists to
  // catch, and `check:arch` would red on the harness itself.
  const backticks = '`'.repeat(3)
  const copy =
    "// A fifth copy of the fence regex the family's one prose reader replaced (bug 0287).\n" +
    `export const FENCE_RE = /(${backticks}|~~~)[\\s\\S]*?\\1/g\n`
  const bad = withProbe(probe, copy, () => sh('npm', ['run', 'check:arch']))
  const named = `${bad.stdout}${bad.stderr}`.includes('__nonvacuity_probe_fence__.mjs')
  const ok = bad.code !== 0 && named
  return { ok, detail: `bad (${where}) → exit ${bad.code}, names the probe: ${named}` }
}

// --- Gate: internal arch (intra-package rules) ---
function gateInternalArch() {
  const bad = withProbe(
    PROBE_CATCH,
    "export function probe() {\n  try {\n    JSON.parse('x')\n  } catch {}\n}\n",
    () => sh(EESS_TS, ['check', 'arch.internal.rules.ts', '--format', 'json']),
  )
  // Exit 1 alone would not say which finding caused it, so require the rule to
  // have fired ON THE PROBE — one record with both. Was a grep for the rule's
  // rendered description, which any rewording would have broken (bug 0110).
  const ok = bad.code === 1 && firedOn(bad, 'eess/no-silent-catch', '__nonvacuity_probe_catch__')
  return { ok, detail: `bad → exit ${bad.code} (eess/no-silent-catch on probe)` }
}

/**
 * ADR-010 §2's "nothing may add a fourth" — plan 0263 Phase 4.
 *
 * The kernel's unforgeable suppression registries are `WeakSet`-backed, and each
 * guards a distinct, named audience. There are TWO homes, not one: the ADR row
 * said `cardinality.ts` was "the sole home" and it never was. A rule written from
 * that text would have reddened on legitimate kernel code on its first run, and
 * the author would have weakened or exempted it — a mechanism that fires on the
 * thing it protects teaches people to switch it off (ADR-009 rule 1).
 *
 * **Both directions, and the second is why the rule is scoped to `WeakSet`.**
 * A third `WeakSet` must red; a `WeakMap` must not, because
 * `packages/core/src/selection-memo.ts` builds two of them as a memo cache. A
 * fixture that only proved the red would let someone "fix" the rule to include
 * `WeakMap` and red the cache with nothing to stop them.
 */
function gateNoNewKernelRegistry() {
  const run = () => sh(EESS_TS, ['check', 'arch.internal.rules.ts', '--format', 'json'])
  // A third registry: must fire, by rule id AND on the probe.
  const third = withProbe(
    PROBE_REGISTRY,
    'const THIRD = new WeakSet<object>()\n' +
      'export const mark = (o: object): void => void THIRD.add(o)\n',
    run,
  )
  // **By severity, not only by id.** `.asSeverity('warn')` on the rule turns it
  // into a report that does not block, and every other arm here stays green —
  // the probe file trips two unrelated hygiene rules, so exit 1 arrives whatever
  // this rule's severity is, and copying `third.code === 1` would not have caught
  // it either. A rule that reports and does not block is the fail-open ADR-009
  // exists for. Measured by a QA review.
  const firedOnThird = violationsOf(third).some(
    (v) =>
      v?.ruleId === 'eess/no-new-kernel-registry' &&
      String(v?.file ?? '').includes('__nonvacuity_probe_registry__') &&
      v?.severity === 'error',
  )

  // A memo cache: must NOT fire. Without this the rule could be widened to
  // `WeakMap` and the repo's own cache would red.
  const memo = withProbe(
    PROBE_REGISTRY,
    'const CACHE = new WeakMap<object, number>()\n' +
      'export const put = (o: object, n: number): void => void CACHE.set(o, n)\n',
    run,
  )
  const quietOnMemo = !firedOn(memo, 'eess/no-new-kernel-registry', '__nonvacuity_probe_registry__')

  // And the two real homes stay exempt with no probe planted at all — otherwise
  // "reds on a third" is satisfied by a rule that reds on the existing two.
  const clean = run()
  const quietOnHomes = !firedOn(clean, 'eess/no-new-kernel-registry')

  // **The census, because the rule alone cannot see two shapes of a fourth.**
  //
  // The rule excludes the two homes by PATH, so a fourth `WeakSet` added INSIDE
  // one of them is invisible — measured: planting one in `cardinality.ts` left
  // `check:arch` green. And the exclusion list *is* the rule, so growing
  // `REGISTRY_HOMES` by one line silently exempts a genuine third registry;
  // nothing discloses a builder `.excluding()` the way the inline-comment
  // suppressions are disclosed. Both were found by review.
  //
  // Counting the occurrences answers both, and is independent of the rule's own
  // exclusions: exactly two `new WeakSet` under `packages/core/src`, one in each
  // named home. ADR-010 §2 is a statement about a POPULATION, so the mechanism
  // that holds it has to count the population.
  const KERNEL_SRC = join(repoRoot, 'packages', 'core', 'src')
  const census = []
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const full = join(dir, entry.name)
      if (entry.isDirectory()) walk(full)
      else if (entry.name.endsWith('.ts')) {
        const hits = (readFileSync(full, 'utf8').match(/new WeakSet\b/g) ?? []).length
        if (hits > 0) census.push({ file: full.slice(repoRoot.length + 1), hits })
      }
    }
  }
  walk(KERNEL_SRC)
  const EXPECTED = [
    { file: 'packages/core/src/cardinality.ts', hits: 1 },
    { file: 'packages/core/src/owns-empty-discovery.ts', hits: 1 },
  ]
  const censusOk =
    census.length === EXPECTED.length &&
    EXPECTED.every((e) => census.some((c) => c.file === e.file && c.hits === e.hits))

  return {
    ok: firedOnThird && quietOnMemo && quietOnHomes && censusOk,
    detail:
      `a third WeakSet \u2192 fired at error severity on its own file: ${firedOnThird}; ` +
      `census \u2192 ${census.map((c) => `${c.file}\u00d7${String(c.hits)}`).join(', ')} (${censusOk ? 'as declared' : 'DRIFTED'}); ` +
      `a WeakMap memo cache \u2192 quiet: ${quietOnMemo}; ` +
      `the two named homes \u2192 quiet: ${quietOnHomes}`,
  }
}

// --- Gate: family (plan 0089 — standalone-sufficiency rules) ---
function gateFamilyReExportIndex() {
  // `collectViolations`: a real kernel export md's own sources don't otherwise
  // touch — importing it (without re-exporting it) is a genuine, isolated
  // re-export-completeness gap, not a pre-existing one this probe rides on.
  //
  // It was `UNSUPPRESSABLE` until plan 0165 Phase 2, which put that name on
  // `KERNEL_PRIVATE_BEFORE_THE_SPLIT` — so the rule started skipping it and this
  // probe injected something the gate is designed to ignore. The harness caught
  // it (bad → exit 0), which is the whole point of the harness; a probe must
  // inject a symbol the rule actually checks, so pick one off no exclusion list.
  const bad = withMutatedFile(
    FAMILY_REEXPORT_INDEX_TARGET,
    "import { collectViolations } from '@nielspeter/eess'",
    () => sh(EESS_TS, ['check', 'family.rules.ts', '--format', 'json']),
  )
  const ok =
    bad.code === 1 &&
    firedNamingPayload(bad, 'family/re-export-complete', 'md/src/index.ts', 'collectViolations')
  return {
    ok,
    detail: `bad → exit ${bad.code} (family/re-export-complete on md/src/index.ts naming 'collectViolations')`,
  }
}

function gateFamilyReExportCrossvalidate() {
  // `diffAware`: a different real kernel export than the index.ts probe uses, so
  // the two probes are provably independent of each other. (Was `byCodepoint`,
  // which plan 0165 Phase 2 moved onto `KERNEL_PRIVATE_BEFORE_THE_SPLIT` — same
  // disarming as above, same fix.)
  const bad = withMutatedFile(
    FAMILY_REEXPORT_CROSSVALIDATE_TARGET,
    "import { diffAware } from '@nielspeter/eess'",
    () => sh(EESS_TS, ['check', 'family.rules.ts', '--format', 'json']),
  )
  const ok =
    bad.code === 1 &&
    firedNamingPayload(bad, 'family/re-export-complete', 'crossvalidate/src/files.ts', 'diffAware')
  return {
    ok,
    detail: `bad → exit ${bad.code} (family/re-export-complete on crossvalidate/src/files.ts naming 'diffAware')`,
  }
}

/**
 * The family rule's OWN vacuity guard — plan 0165 Phase 2.
 *
 * The three probes above all inject a MISSING re-export, so every one of them
 * assumes the package still imports the kernel at all. None can catch the state
 * plan 0165's engine copy actually produced: `packages/ts/src` importing
 * `@nielspeter/eess` in ZERO files, where the rule has nothing to examine and
 * exits 0. Measured — `check:family` was green through that entire baseline,
 * green *because* the boundary it guards had been deleted.
 *
 * So this probe empties a dialect's kernel imports instead of breaking one, and
 * requires the gate to red. Gherkin, because it is the smallest such package
 * (one file) and because using a different dialect than the other three probes
 * keeps them independent.
 */
function gateFamilyKernelImportsEmptied() {
  // EVERY source file in the package, not just its entry. `builder.ts` imports
  // the kernel across four lines and `index.ts` re-exports the same four names;
  // stripping only the entry left `needed` non-empty (measured) and the probe
  // tested the ordinary missing-re-export path instead of the vacuity path.
  const dir = join(repoRoot, 'packages', 'gherkin', 'src')
  const targets = readdirSync(dir)
    .filter((f) => f.endsWith('.ts'))
    .map((f) => join(dir, f))
  const originals = new Map(targets.map((t) => [t, readFileSync(t, 'utf8')]))
  for (const [t, o] of originals) pendingRestores.set(t, o)
  // Matches a whole import/export declaration, however many lines it spans,
  // without running past the next `from '` — so it can never swallow the
  // statement after it.
  const KERNEL_DECL = /(?:^|\n)(?:import|export)(?:(?!from ')[\s\S])*?from '@nielspeter\/eess'/g
  let bad
  try {
    for (const [t, o] of originals) writeFileSync(t, o.replace(KERNEL_DECL, ''))
    bad = sh(EESS_TS, ['check', 'family.rules.ts', '--format', 'json'])
  } finally {
    for (const [t, o] of originals) {
      writeFileSync(t, o)
      pendingRestores.delete(t)
    }
  }
  // The finding must name the RULE and the emptied package, and say what is
  // wrong — an exit code alone cannot tell this apart from the ordinary
  // missing-re-export failure the three probes above already cover.
  const ok =
    bad.code === 1 &&
    firedOn(bad, 'family/re-export-complete', 'gherkin/src/index.ts') &&
    /imports NOTHING from @nielspeter\/eess/.test(bad.stdout + bad.stderr)
  return {
    ok,
    detail: `bad → exit ${bad.code} (gherkin's whole src emptied of kernel imports)`,
  }
}

function gateFamilyReExportAggregation() {
  // Injects into a NON-entry file (model/document.ts), not index.ts itself —
  // the two probes above both mutate the entry file, so neither can tell a
  // genuine whole-package scan (packageSourceFiles in family-re-exports.mjs)
  // from one silently collapsed to the entry file alone (found in review:
  // corrupting that one line left both existing probes green). The
  // violation must still name md/src/index.ts (the entry, per this rule's
  // own `file: entry.getFilePath()`) even though the missing import lives
  // in a sibling file — proof the aggregation actually reads the whole
  // package, not just the file under direct suspicion.
  // **The payload's premise is asserted — and the reason is NOT the one this
  // comment used to give.** It said the payload had rotted once (ADR-011 moved
  // `remedyRepeatsMessage` behind `/internal`) and would rot again when plan
  // 0263 Phase 5 deleted `throwIfViolations`, each time turning the violating
  // input legal and this probe "green for nothing". A testing review measured
  // that and it is false in both directions. `reExportsWhatBodyUsesWithAllowlist`
  // is purely syntactic on the module SPECIFIER: it never asks whether the
  // imported name exists on the kernel root. Measured here — injecting
  // `throwIfViolations` (deleted), `remedyRepeatsMessage` (behind `/internal`)
  // and a fabricated `totallyMadeUpSymbolXyz` each fired the rule.
  //
  // So a payload that stops violating does not leave this row GREEN. It leaves
  // it RED, with no violation to point at. That is the failure this guard is
  // actually worth having, and it is a diagnosis, not a fail-closed repair: it
  // turns "expected a violation, got none" into "the payload stopped violating,
  // pick a new symbol". The distinction matters because the old comment claimed
  // a fail-open this fixture never had, in a fixture whose whole subject is
  // fail-open claims.
  //
  // A symbol stops owing md a re-export by exactly three routes, all in
  // `scripts/lib/family-re-exports.mjs`: `KERNEL_INTERNAL`,
  // `KERNEL_PRIVATE_BEFORE_THE_SPLIT`, and that package's `ALLOWLIST` entry.
  // Two of the three are checked below, because they — not "is it on the root" —
  // are what makes a payload stop violating.
  //
  //
  // A fourth condition is a standing constraint rather than a check: the payload
  // must be a kernel symbol **md's own source never imports**. `check:family`
  // obliges a dialect to re-export every kernel symbol its source imports, so
  // the day `packages/md/src/**` reaches for this name the two pull opposite
  // ways. `hasEvidence` sits on the same kernel-root line as
  // `mergeCollectResults`, which md re-exports precisely so a standalone eess-md
  // consumer can build an ADR-014 receipt — so the same argument reaches this
  // payload and its half-life may be short. It fails loudly, which is the right
  // direction, and the failure names the cause.
  // `hasEvidence` until 2026-09-10, when bug 0276 gave md the whole receipt seam
  // and the payload stopped violating. The guard below caught it and said so —
  // "md re-exports it: true" — which is the entire reason that guard exists, and
  // is why this line is a one-word edit rather than an afternoon.
  //
  // `generateBaseline` is a baseline concept: md has no baseline, so its source
  // has no reason to reach for one, which is what keeps it out of the re-export
  // its own imports would force.
  const PAYLOAD = 'generateBaseline'
  const MD = 'md'

  // **What decides whether this probe is still valid, measured rather than
  // assumed.** The rule is syntactic on the module specifier, so it fires on any
  // name imported from `@nielspeter/eess` — including one that does not exist.
  // The payload therefore stops violating by exactly two routes: md already
  // re-exports it, or an exemption set names it. Those are what is asserted.
  //
  // `KERNEL_INTERNAL` and `KERNEL_PRIVATE_BEFORE_THE_SPLIT` are both empty
  // today, so those arms cannot fire. `ALLOWLIST[md]` is the route a future
  // author would actually use, and a testing review measured that adding
  // `md: new Set(['hasEvidence'])` there produced precisely the "expected a
  // violation, got none" mystery this guard exists to convert into an
  // instruction. It was named in the comment and unreadable in the code, because
  // `ALLOWLIST` was module-local. It is exported now, and checked here.
  const exempt =
    KERNEL_INTERNAL.has(PAYLOAD) ||
    KERNEL_PRIVATE_BEFORE_THE_SPLIT.has(PAYLOAD) ||
    (ALLOWLIST[MD]?.has(PAYLOAD) ?? false)

  // md's re-exports, read as export STATEMENTS rather than as a mention of the
  // name — a farewell comment is not an export. This side is the fail-CLOSED
  // one: a stray textual match here only ever reds the row.
  //
  // **A second derivation of "what md re-exports", and the limit is stated.**
  // The rule itself uses `reachableExportNames`, which walks
  // `getExportedDeclarations()` and so resolves `export * from` chains and
  // pre-alias names. This regex sees neither. They agree only because md's index
  // currently has neither shape — a testing review's finding, kept as a note
  // rather than closed: `reachableExportNames` is module-local and wants a
  // ts-morph project this script does not build, so importing it would make the
  // guard heavier than the fixture it guards. If md's index ever grows an
  // `export *`, this reads "not re-exported" and the row reds with a confusing
  // message. Loud, and now written down.
  const mdExports = (() => {
    const names = new Set()
    const src = readFileSync(join(repoRoot, 'packages', MD, 'src', 'index.ts'), 'utf8')
    for (const m of src.matchAll(/export\s+(?:type\s+)?\{([^}]*)\}/g)) {
      for (const raw of m[1].split(',')) {
        const n = raw
          .trim()
          .split(/\s+as\s+/)
          .pop()
          ?.trim()
        if (n) names.add(n)
      }
    }
    return names
  })()
  const notReExported = !mdExports.has(PAYLOAD)

  // **There is deliberately no "is it on the kernel root" check.** Two review
  // rounds went into that sentence. The first version made kernel-root
  // membership a hard failure, which is wrong twice over. The comment above
  // proves the rule never asks whether the name exists there, so a payload moved
  // behind `/internal` would still be a perfectly good violating input while
  // this guard reddened claiming it "no longer violates" — a false diagnosis.
  // And the check read file text, so a farewell comment QUOTING the old export
  // statement satisfied it: a measured fail-open, in the one half of the guard
  // that could fail open. Dropping the check removes both. Whether the symbol is
  // real is a realism question for the reader, not a validity question for the
  // fixture.
  if (!notReExported || exempt) {
    return {
      ok: false,
      detail:
        `PAYLOAD '${PAYLOAD}' no longer violates: md re-exports it: ${String(!notReExported)}, ` +
        `named by an exemption set (KERNEL_INTERNAL / KERNEL_PRIVATE_BEFORE_THE_SPLIT / ` +
        `ALLOWLIST.${MD}): ${String(exempt)}. Pick a kernel symbol md's source does not import, ` +
        `md's index does not re-export, and no exemption set names — otherwise this row reds ` +
        `with no violation to point at.`,
    }
  }

  const bad = withMutatedFile(
    FAMILY_REEXPORT_AGGREGATION_TARGET,
    `import { ${PAYLOAD} } from '@nielspeter/eess'`,
    () => sh(EESS_TS, ['check', 'family.rules.ts', '--format', 'json']),
  )
  // **The finding must name the PAYLOAD, not merely the rule and the entry.**
  // Exit 1 plus `family/re-export-complete` on `md/src/index.ts` is satisfied by
  // any OTHER md re-export gap, so an unrelated regression elsewhere in md would
  // carry this row green while the injected import violated nothing. Measured by
  // a testing review, which dropped md's `validateOverrides` re-export and used a
  // payload md already carries: the row went green on a dead payload. The
  // discriminator was there all along: the message names the symbol.
  //
  // A first version of this comment said "the sibling fixture one function up
  // already asserts its own message this way" — that sibling is
  // `gateFamilyKernelImportsEmptied`, and the two family RE-EXPORT probes above
  // had the identical hole. A second review round measured both. The defect was
  // found in one of three and fixed in one of three; `firedNamingPayload` now
  // carries the discriminator for all three.
  //
  // Read off the PARSED violation, not the raw stream. The first cut tested
  // `/"hasEvidence"/` against `stdout`, which is `--format json`, so the message's
  // own quotes arrive escaped as `\"hasEvidence\"` and the pattern could not
  // match — the fixture went red on its own assertion. A gate that keys on
  // rendered text is the thing this repo keeps relearning; this one keys on the
  // record.
  const namesPayload = firedNamingPayload(
    bad,
    'family/re-export-complete',
    'md/src/index.ts',
    PAYLOAD,
  )
  const ok = bad.code === 1 && namesPayload
  return {
    ok,
    detail:
      `bad → exit ${bad.code} (family/re-export-complete named on md/src/index.ts ` +
      `and naming '${PAYLOAD}': ${String(namesPayload)}, injected in model/document.ts)`,
  }
}

// --- Gate: baseline (the shipped `recommended` preset via check:baseline) ---
function gateBaseline() {
  // The `eval` sits at MODULE scope, outside any function, deliberately (bug 0333). Inside a
  // function it is the one position the floor read before that fix too, so this probe stayed green
  // with the fix reverted — measured by the enforcement review: putting the three `subject: 'module'`
  // lines back left this row passing. A probe that cannot tell the capability from its absence is
  // the shape this whole gate exists to catch.
  const bad = withProbe(
    PROBE_EVAL,
    "eval('1 + 1')\nexport function probe() {\n  return 1\n}\n",
    () => sh(process.execPath, [join('scripts', 'check-baseline.mjs'), '--format', 'json']),
  )
  // One record carrying both the probe file and the rule id. This used to assert
  // the rule's rendered *description* ("call to 'eval'") because check-baseline
  // had no --format flag; it now has one (bug 0110), so no gate keys on prose.
  const ok =
    bad.code === 1 && firedOn(bad, 'preset/recommended/no-eval', '__nonvacuity_probe_eval__')
  // No clean run here (bug 0656): this row's job is "the gate can fail". The clean tree is
  // `check:baseline`'s own run in CI's `test` job, which must be green to merge, so a second
  // run here decided nothing (it never entered `ok`, bug 0129) and cost a whole gate run.
  return {
    ok,
    detail: `bad → exit ${bad.code} (preset/recommended/no-eval on probe)`,
  }
}

// --- Gate: diagram (eess-mermaid) ---
function gateDiagram() {
  // --format json so the ruleId is literally present: `/violation/i` matched any
  // output containing the word, and never checked which rule fired (bug 0109).
  const r = sh(EESS_MERMAID, [
    'check',
    'scripts/nonvacuity/bad-diagram.rules.ts',
    '--format',
    'json',
  ])
  const ok = r.code === 1 && firedOn(r, 'diagram/kernel-stereotype')
  return { ok, detail: `exit ${r.code} (diagram/kernel-stereotype)` }
}

// --- Gate: spec (eess-ts running a cross-dialect spec↔code correspondence) ---
function gateSpec() {
  // --format json so the ruleId is literally present (terminal format prints the
  // rule description, not the id).
  const r = sh(EESS_TS, ['check', 'scripts/nonvacuity/bad-spec.rules.ts', '--format', 'json'])
  const ok = r.code === 1 && firedOn(r, 'spec/nonvacuity-probe')
  return { ok, detail: `exit ${r.code} (spec/nonvacuity-probe)` }
}

// --- Gate: corpus/terminal-exit (bug 0548) ---
// The command CI runs, with no flags, on a corpus with one broken link: it must exit 1, list the
// finding and print the red summary. Deleting the terminal path's exit statement reds this row (and
// the rows that assert terminal-only text). A terminal exit computed from the violation list again,
// which leaves the ADR findings out, does not: `corpus/adr-production` is the row that reds it.
function gateCorpusTerminalExit() {
  const probe = PROBE_CORPUS_TERMINAL_EXIT
  const terminal = withProbe(
    probe,
    '# Non-vacuity probe\n\n[gone](./__nonvacuity_terminal_exit_gone__.md)\n',
    () => sh(process.execPath, [join('scripts', 'check-corpus.mjs')]),
  )
  const listed = terminal.stderr.includes('__nonvacuity_terminal_exit_gone__.md')
  const red = /✗ corpus integrity — \d+ violation\(s\)/.test(terminal.stderr)
  return {
    ok: terminal.code === 1 && listed && red,
    detail: `terminal exit ${terminal.code}, finding listed: ${listed}, red summary: ${red}`,
  }
}

// --- Gate: corpus/in-process-leak-caught (plan 0662) ---
// The falsifier of the shard-end check's agreement half, through the shard end's own judgement,
// `corpusAgreementResult`: its comparison run with the per-run reset left out, after one warm run,
// must be judged FAILED on agreement (the kernel's comment suppressions accumulate into
// `commentSuppressed`) while the memo stays warm, and run with the reset must be judged OK. If the
// comparison were made blind, or the judgement ignored it, the first half would pass and this row red.
function gateCorpusInProcessLeakCaught() {
  corpusInProcess(['--format', 'json'], { reset: false })
  const leaked = corpusAgreementResult({ compare: () => corpusAgreementCompare({ reset: false }) })
  const cleaned = corpusAgreementResult()
  const seen = !leaked.ok && leaked.warm
  return {
    ok: seen && cleaned.ok,
    detail: `without the reset, judged ${leaked.ok ? 'OK' : 'FAILED'} (${leaked.line}); with it, judged ${cleaned.ok ? 'OK' : 'FAILED'}`,
  }
}

// --- Gate: corpus/in-process-throw-is-harness-error (plan 0662) ---
// Through the real `runCheckCorpus`, its body replaced by one that writes and then throws: the throw
// must escape it (the harness's exit 2, never the gate's 1), and both write functions must be the
// ones the harness had before. A catch-all in `runCheckCorpus` would make it exit 1, and a missing
// `finally` would leave the harness's output captured; either reds this row.
function gateCorpusInProcessThrowIsHarnessError() {
  const writes = [process.stdout.write, process.stderr.write]
  const r = corpusInProcess(['--format', 'json'], {
    run: (argv) =>
      runCheckCorpus(argv, {
        gate: () => {
          process.stderr.write('written before the throw\n')
          throw new Error('non-vacuity probe: the gate threw')
        },
      }),
  })
  const restored = process.stdout.write === writes[0] && process.stderr.write === writes[1]
  const named = r.stderr.includes('non-vacuity probe: the gate threw')
  return {
    ok: r.code === 2 && named && restored,
    detail: `exit ${r.code}, the throw named: ${named}, both streams restored: ${restored}`,
  }
}

// --- Gate: corpus/in-process-memo-warm (bug 0666) ---
// The falsifier of the shard-end check's warm half, through the shard end's own judgement,
// `corpusAgreementResult`, judging one in-process gate run (the agreement half is the leak row's):
// with the caches cleared it must be judged COLD, and run again it must be judged warm. If the
// judgement ignored the memo, or the memo stopped holding the corpus, this row reds.
function gateCorpusInProcessMemoWarm() {
  const once = () => {
    corpusInProcess([])
    return { agree: true, probeLive: true, cleanDiff: undefined, probeDiff: undefined }
  }
  clearRegisteredCaches()
  const cold = corpusAgreementResult({ compare: once })
  const warm = corpusAgreementResult({ compare: once })
  const ok = !cold.ok && !cold.warm && warm.ok && warm.warm
  return {
    ok,
    detail: `caches cleared: judged ${cold.ok ? 'OK' : 'FAILED'}, ${String(cold.parsed)} text(s) parsed; again: judged ${warm.ok ? 'OK' : 'FAILED'}, ${String(warm.parsed)} parsed, at most ${String(WARM_PARSES)}`,
  }
}

// --- Gate: corpus/adr-production (bug 0548) ---
// The ADR check through the production script. `corpus/adr` runs the `bad-adr.mjs` fixture, so
// nothing tied an ADR finding to `check-corpus.mjs`'s exits: deleting the receipt member that adds
// the ADR findings left both exits green (measured by the enforcement review of bug 0548). A real
// ADR's `## Enforcement` heading renamed away must fire `adr/enforcement-declared` on that file in
// the json run, and the command CI runs must exit 1 under its ADR heading. The ADR findings are the
// ones the terminal's violation list leaves out, so this row's terminal run is also the one that
// reds a terminal exit computed from that list again: bug 0548's own shape.
function gateCorpusAdrProduction() {
  const adr = join(repoRoot, 'adr', '001-toolchain-node-vitest-eslint-prettier.md')
  const { json, terminal } = withRewrittenFile(
    adr,
    (t) => t.replace(/^## Enforcement$/m, '## Enforcement, renamed away'),
    () => ({
      json: sh(process.execPath, [join('scripts', 'check-corpus.mjs'), '--format', 'json']),
      terminal: sh(process.execPath, [join('scripts', 'check-corpus.mjs')]),
    }),
  )
  const fired = firedOn(
    json,
    'adr/enforcement-declared',
    '001-toolchain-node-vitest-eslint-prettier.md',
  )
  const headed = terminal.stderr.includes('ADR enforcement failed:')
  // Only ADR findings, or the terminal run stops proving the exit: a finding of a rule the terminal
  // lists (a broken link to the renamed heading's anchor, say) would keep a terminal exit computed
  // from that list at 1 (the enforcement review's re-check of bug 0548).
  const onlyAdr = violationsOf(json).every((v) => String(v?.ruleId ?? '').startsWith('adr/'))
  return {
    ok: json.code === 1 && fired && onlyAdr && terminal.code === 1 && headed,
    detail: `bad → json exit ${json.code}, adr/enforcement-declared on ADR-001: ${fired}, only ADR findings: ${onlyAdr}; terminal exit ${terminal.code}, under its ADR heading: ${headed}`,
  }
}

// --- Gate: corpus/links (both regions) and corpus/pointers ---
// Bug 0127: `bad-links.mjs`/`bad-pointers.mjs` rebuilt their own rule with
// their own id, proving only that the underlying condition fires over a
// fixture corpus built by hand — nothing bound it to the production script.
// These plant a probe in the real corpus and run `scripts/check-corpus.mjs`
// itself.
//
// One run since bug 0548. The two paragraphs below are why there were two: the
// terminal path exited on its own list, so only a terminal run proved a rule
// reached CI's exit. Since bug 0548 both exits read one verdict, so a json exit
// of 1 is the terminal exit too, and one row, `corpus/terminal-exit`, proves the
// terminal exit statement itself. Three rows still run the terminal path for
// what only it prints: `corpus/links/fragment-reach` (the "not judged" count),
// the one-dead-check row (the emitter's finding beside healthy counts) and the
// inert-exclusion row (the diagnostic).
//
// Two runs, not one — found on THIS fix by three independent reviewers,
// 2026-08-14 (the line pointers in this paragraph are that day's). `--format
// json` returns through its own early exit (`check-corpus.mjs:141-145`); the terminal path CI actually runs
// (`"check:corpus": "node scripts/check-corpus.mjs"`, no flags) computes
// failure separately and exits at `:201`. A gate that only ever passes
// `--format json` proves the violation-collection logic, never the exit
// statement that makes the script a gate — the exact shell/core split bug
// 0106 already named on `check:release` (see `release/gate-fails-the-build`
// below). Measured: deleting `check-corpus.mjs:201` alone left all three
// corpus rows green while `npm run check:corpus` printed a real violation and
// exited 0. So the json run is for `firedOn`'s machine-readable rule+file
// identity; the terminal run is the one that actually asserts CI's exit code
// — it replaces the old purely-informational `clean` direction, since a
// second real assertion is worth more than a decorative one.
function gateCorpusProbe(probePath, probeContent, ruleId, fileFragment) {
  const json = withProbe(probePath, probeContent, () => corpusInProcess(['--format', 'json']))
  const ok = json.code === 1 && firedOn(json, ruleId, fileFragment)
  return { ok, detail: `bad → json exit ${json.code} (${ruleId}, ${fileFragment})` }
}

/**
 * `gateCorpusProbe` for a probe that needs its own directory (`withProbeDir`), asserting the rule
 * fired on EVERY fragment, so a rule that fires on the probe alone cannot pass (plan 0459), and
 * that one of its findings says `says`. It used to read `says` off a second, terminal run, because
 * a probe directory under `work/` can red another rule and a bare exit would be borrowed; the rule's
 * own finding saying it is the stricter form (bug 0548).
 */
function gateCorpusProbeDir(dir, probePath, probeContent, ruleId, fileFragments, says) {
  const json = withProbeDir(dir, probePath, probeContent, () =>
    corpusInProcess(['--format', 'json']),
  )
  const said = violationsOf(json).some(
    (v) => v?.ruleId === ruleId && String(v?.message ?? '').includes(says),
  )
  const ok = json.code === 1 && fileFragments.every((f) => firedOn(json, ruleId, f)) && said
  return {
    ok,
    detail: `bad → json exit ${json.code} (${ruleId}, ${fileFragments.join(' + ')}), says "${says}": ${said}`,
  }
}

const CORPUS_PROBE_DUP_MD = '# Non-vacuity probe\n\nA record that reuses a number already taken.\n'

/** Plan 0459: a flat record's number (a fixed bug's), reused. Both members must be named. */
function gateCorpusRecordNumberFlat() {
  return gateCorpusProbeDir(
    PROBE_CORPUS_DUP_DIR,
    join(PROBE_CORPUS_DUP_DIR, '0439-dup.md'),
    CORPUS_PROBE_DUP_MD,
    'corpus/record-number-unique',
    [
      'work/__nonvacuity_probe_dup__/0439-dup.md',
      'work/bugs/fixed/0439-the-family-fails-to-load-under-bun-from-eess-0-5-1.md',
    ],
    'has the same record number as 1 other',
  )
}

/** Plan 0459: the directory-form record's number (`work/spikes/0001-…/README.md`), reused. */
function gateCorpusRecordNumberDirForm() {
  return gateCorpusProbeDir(
    PROBE_CORPUS_DUP_DIR,
    join(PROBE_CORPUS_DUP_DIR, '0001-dup.md'),
    CORPUS_PROBE_DUP_MD,
    'corpus/record-number-unique',
    [
      'work/__nonvacuity_probe_dup__/0001-dup.md',
      'work/spikes/0001-eess-over-ts-archunit/README.md',
    ],
    'has the same record number as 1 other',
  )
}

// --- Gate: corpus/record-mention/* (plans 0541 and 0542) ---
// The production `scripts/check-corpus.mjs`, run in the main tree with an ephemeral probe under
// `work/bugs/` (a live probe, `Draft`) or `work/bugs/fixed/` (a done one, `Fixed`): each probe is a
// well-formed record, so a run with only its mention linked is green, and exit 0 proves the remedy.
// Since plan 0542, Phase 9, every unlinked mention is red whatever any base holds, and the rule
// says the remedy by cause. Each row asserts the exact set of this rule's findings, so a missing and
// an extra finding both fail it. `check:integrity` names a leftover probe directory by its prefix.
//
// The rows need `check:corpus` green without their probes: an unlinked mention elsewhere in the tree
// breaks the red halves' exact sets, and any other red keeps a green half at exit 1. `validate` runs
// `check:corpus` first and CI checks out clean, so this bites only a standalone local run on a dirty
// tree; run `npm run check:corpus` first. Probe targets are ADRs, whose paths do not change when a
// record closes: ADR-016 is past ts-archunit's range, ADR-009 inside it.
const MENTION_PROBE_DIR = join(repoRoot, 'work', 'bugs', '__nonvacuity_probe_mention__')
const MENTION_PROBE_DONE_DIR = join(
  repoRoot,
  'work',
  'bugs',
  'fixed',
  '__nonvacuity_probe_mention__',
)
const MENTION_PROBE_REL = 'work/bugs/__nonvacuity_probe_mention__'
const MENTION_PROBE_DONE_REL = 'work/bugs/fixed/__nonvacuity_probe_mention__'
const RECORD_MENTION_IDS = [
  'corpus/record-mention-is-a-link',
  'corpus/record-mention-target',
  'corpus/record-mention-waiver',
  'corpus/record-mention-left-out',
  'corpus/record-mention-key-shared',
  'md/unread-mention',
]

function gitIn(cwd, args, env, input) {
  const r = spawnSync('git', args, {
    cwd,
    encoding: 'utf8',
    env: env ?? process.env,
    ...(input === undefined ? {} : { input }),
  })
  if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${(r.stderr ?? '').trim()}`)
  return (r.stdout ?? '').trim()
}

/** How many times `corpusInProcess` ran the gate in this process, and how many it sent to a fresh one. */
const corpusRuns = { inProcess: 0, fresh: 0 }

/**
 * `scripts/check-corpus.mjs` run in this process (plan 0662), returning what `sh()` returns for the
 * same command, so no row's assertion changes. The parse memo stays warm between calls, so a row
 * re-parses only what it changed.
 *
 * - **A rewritten module goes to a fresh process.** A loaded module does not see its file rewritten,
 *   so while any code file is pending restore (`pendingRestores`), the gate runs as a child, as before.
 *   `emitter/one-dead-check` rewrites the gate itself.
 * - **The environment is the child's.** `sh()` strips `GITHUB_ACTIONS` and `CI` so the output cannot
 *   switch to annotations; this does the same for the call, and restores them.
 * - **State one run leaves for the next is reset:** the kernel's comment suppressions, the one entry
 *   of plan 0662's inventory decided "reset". Everything else is kept, each for the reason the plan
 *   records.
 * - **A throw is the harness's error, exit 2**, never the gate's exit 1.
 *
 * `run` and `reset` exist for the two rows that prove the last two points; every other caller
 * passes neither.
 */
function corpusInProcess(args, { run = runCheckCorpus, reset = true } = {}) {
  if (process.cwd() !== repoRoot) {
    throw new Error(`corpusInProcess: the working directory is ${process.cwd()}, not ${repoRoot}`)
  }
  const rewrittenCode = [...pendingRestores.keys()].filter((path) =>
    /\.(?:mjs|cjs|js|ts|mts|cts|json)$/.test(path),
  )
  if (rewrittenCode.length > 0) {
    corpusRuns.fresh++
    return sh(process.execPath, [join('scripts', 'check-corpus.mjs'), ...args])
  }
  corpusRuns.inProcess++
  const saved = { GITHUB_ACTIONS: process.env.GITHUB_ACTIONS, CI: process.env.CI }
  delete process.env.GITHUB_ACTIONS
  delete process.env.CI
  try {
    if (reset) resetCommentSuppression()
    const r = run([process.execPath, join(repoRoot, 'scripts', 'check-corpus.mjs'), ...args])
    return { code: r.code, out: r.stdout + r.stderr, stdout: r.stdout, stderr: r.stderr }
  } catch (err) {
    const message = err instanceof Error ? (err.stack ?? err.message) : String(err)
    console.log(
      `nonvacuity: check-corpus.mjs threw in process (the harness's error, exit 2):\n${message}`,
    )
    return {
      code: 2,
      out: message,
      stdout: '',
      stderr: `check-corpus threw in process: ${message}`,
    }
  } finally {
    for (const [key, value] of Object.entries(saved)) {
      if (value === undefined) delete process.env[key]
      else process.env[key] = value
    }
  }
}

/** The first line two texts differ at, for a finding that says where, or `undefined` when equal. */
function firstDifference(a, b) {
  const x = a.split('\n')
  const y = b.split('\n')
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if (x[i] !== y[i])
      return `line ${String(i + 1)}: in process "${x[i] ?? ''}", fresh "${y[i] ?? ''}"`
  }
  return undefined
}

/**
 * Plan 0662, Design 5: the gate run in this process and in a fresh one must agree. On the clean
 * tree, the whole terminal output, elapsed times masked: every per-check count, not only the exit
 * code. With a probe planted (one broken link, and one waived, so the kernel records a comment
 * suppression), the full `--format json` output. `reset: false` runs the in-process side without
 * the per-run reset, for the row that proves this comparison sees a leak. It sees state that
 * survives to the end and changes what the gate prints; a leak that flips one row mid-run and is
 * gone by the end is not seen here, which is why each mutable state is reset per run.
 */
function corpusAgreementCompare({ reset = true } = {}) {
  const mask = (text) => text.replace(/\(\d+(?:\.\d+)?m?s\)/g, '(T)')
  const fresh = (args) => sh(process.execPath, [join('scripts', 'check-corpus.mjs'), ...args])
  const cleanIn = corpusInProcess([], { reset })
  const cleanFresh = fresh([])
  const { probeIn, probeFresh } = withProbe(
    PROBE_CORPUS_AGREEMENT,
    '# Non-vacuity probe\n\n[gone](./__nonvacuity_agreement_gone__.md)\n\n' +
      '<!-- eess-exclude corpus/broken-links: the agreement probe needs one comment suppression -->\n' +
      '[waived](./__nonvacuity_agreement_waived__.md)\n',
    () => ({
      probeIn: corpusInProcess(['--format', 'json'], { reset }),
      probeFresh: fresh(['--format', 'json']),
    }),
  )
  const cleanDiff =
    cleanIn.code !== cleanFresh.code
      ? `exit ${String(cleanIn.code)} in process, ${String(cleanFresh.code)} fresh`
      : (firstDifference(cleanIn.stdout, cleanFresh.stdout) ??
        firstDifference(mask(cleanIn.stderr), mask(cleanFresh.stderr)))
  const probeDiff =
    probeIn.code !== probeFresh.code
      ? `exit ${String(probeIn.code)} in process, ${String(probeFresh.code)} fresh`
      : firstDifference(probeIn.stdout, probeFresh.stdout)
  // The probe must red, name itself and carry a suppression, or the comparison judged nothing.
  const probeLive =
    probeFresh.code === 1 &&
    probeFresh.stdout.includes('__nonvacuity_agreement_gone__') &&
    probeFresh.stdout.includes('__nonvacuity_agreement_waived__')
  return {
    agree: cleanDiff === undefined && probeDiff === undefined,
    probeLive,
    cleanDiff,
    probeDiff,
  }
}

/**
 * The shard-end check's judgement, printing nothing (plan 0662, Design 5; bug 0666): the agreement
 * of in-process and fresh output, and the parse memo warm across the in-process runs it makes. The
 * shard end and both falsifier rows call this one function, so a judgement weakened here reds a row:
 * `corpus/in-process-leak-caught` its agreement half, `corpus/in-process-memo-warm` its warm half.
 * `compare` is the comparison it judges; the memo row passes one that runs the gate once in process
 * and agrees, since its warm half needs only the parse count, not eight gate runs.
 */
function corpusAgreementResult({ compare = corpusAgreementCompare } = {}) {
  const parsesBefore = parseMemoStats().parses
  const r = compare()
  const parsed = parseMemoStats().parses - parsesBefore
  const warm = parsed <= WARM_PARSES
  const ok = r.agree && r.probeLive && warm
  const line =
    `clean tree ${r.cleanDiff === undefined ? 'identical' : `in process and fresh DIFFER at ${r.cleanDiff}`}, ` +
    `probe ${r.probeDiff === undefined ? 'identical' : `in process and fresh DIFFER at ${r.probeDiff}`}` +
    (r.probeLive ? '' : '; the probe did not red with both its links, so nothing was compared') +
    `; the parse memo ${warm ? 'warm' : 'COLD'}: ${String(parsed)} text(s) parsed in process, at most ` +
    `${String(WARM_PARSES)}` +
    (warm
      ? ''
      : ' (the corpus outgrew the memo cap in packages/md/src/model/prose.ts, or the caches were cleared between runs; bug 0666)')
  return { ok, warm, parsed, line }
}

/** The shard-end check (plan 0662, Design 5): prints on every run, and reds on a disagreement. */
function corpusInProcessAgreement() {
  const before = { ...corpusRuns }
  if (before.inProcess === 0) {
    console.log(
      `nonvacuity: corpus in-process agreement — not run · no in-process run of check-corpus.mjs ` +
        `(${String(before.fresh)} sent to a fresh process)`,
    )
    return true
  }
  const r = corpusAgreementResult()
  console.log(
    `nonvacuity: corpus in-process agreement — ${r.ok ? 'OK' : 'FAILED'} · after ` +
      `${String(before.inProcess)} in-process run(s) of check-corpus.mjs and ${String(before.fresh)} ` +
      `sent to a fresh process: ${r.line}`,
  )
  return r.ok
}

/** `scripts/check-corpus.mjs` from the main tree, in `cwd`. */
function runCorpusScript(args, { cwd = repoRoot } = {}) {
  const env = { ...process.env }
  delete env.GITHUB_ACTIONS
  delete env.CI
  const r = spawnSync(process.execPath, [join(repoRoot, 'scripts', 'check-corpus.mjs'), ...args], {
    cwd,
    encoding: 'utf8',
    env,
    maxBuffer: 256 * 1024 * 1024,
  })
  const stdout = r.stdout ?? ''
  const stderr = r.stderr ?? ''
  return { code: r.status ?? 2, out: stdout + stderr, stdout, stderr }
}

/**
 * True when this rule's findings in `r` are exactly `expected`: each entry is
 * `[ruleId, fileFragment?, messageFragment?, suggestionFragment?]`, matched by a distinct finding,
 * and no other finding of the rule's ids is present. Each id is recorded through `firedOn`, so the
 * rule-id audit sees it.
 */
function exactMentionFindings(r, expected) {
  const found = violationsOf(r).filter((v) => RECORD_MENTION_IDS.includes(v?.ruleId))
  const left = [...found]
  for (const [ruleId, fileFragment, messageFragment, suggestionFragment] of expected) {
    if (!firedOn(r, ruleId, fileFragment)) return false
    const at = left.findIndex(
      (v) =>
        v.ruleId === ruleId &&
        (fileFragment === undefined || String(v.file ?? '').includes(fileFragment)) &&
        (messageFragment === undefined || String(v.message ?? '').includes(messageFragment)) &&
        (suggestionFragment === undefined ||
          String(v.suggestion ?? '').includes(suggestionFragment)),
    )
    if (at === -1) return false
    left.splice(at, 1)
  }
  return left.length === 0
}

/** A well-formed probe record: a title, a State its folder accepts, and `body`. */
const probeRecord = (body, state = 'Draft') =>
  `# Probe\n\n## Status\n\n- **State:** ${state} — a non-vacuity probe\n\n${body}\n`

/**
 * A probe record titled as its lane titles a record, by the number in its file name, so
 * `corpus/record-number-in-title` (plan 0556) judges it green and the gate stays green but for the
 * finding a row plants. A probe with no number in its name keeps its title.
 */
const titledProbe = (rel, text) => {
  const n = /(?:^|\/)(\d{4})-[^/]*\.md$/.exec(rel)?.[1]
  return n === undefined ? text : text.replace(/^# Probe\n/, `# Bug ${n}: a non-vacuity probe\n`)
}

/** True for a path inside one of the two probe folders, which `withMentionProbes` removes. */
const isMentionProbe = (rel) => {
  const norm = posix.normalize(rel)
  return norm.startsWith(`${MENTION_PROBE_REL}/`) || norm.startsWith(`${MENTION_PROBE_DONE_REL}/`)
}

/** Write `files` (repository-relative path → text), run `fn`, and remove the probe folders. */
function withMentionProbes(files, fn) {
  try {
    for (const [rel, text] of Object.entries(files)) {
      // Only a probe folder is removed afterwards, so nothing else may be written.
      if (!isMentionProbe(rel)) throw new Error(`a mention probe outside the probe folders: ${rel}`)
      mkdirSync(dirname(join(repoRoot, rel)), { recursive: true })
      writeFileSync(join(repoRoot, rel), titledProbe(rel, text))
    }
    return fn()
  } finally {
    rmSync(MENTION_PROBE_DIR, { recursive: true, force: true })
    rmSync(MENTION_PROBE_DONE_DIR, { recursive: true, force: true })
  }
}

/**
 * Red on both exits with exactly `expected`, each printed by the terminal path CI runs; then, with
 * `remedied` written in, green on both: exit 0 and none of the rule's findings. `remedied` maps a
 * path to its text, to a function of the red run's JSON that writes the text, so a row can write in
 * the very link the finding suggested, or to `null`, which removes the file.
 */
function mentionRedThenGreen({ files, expected, remedied, extra }) {
  return withMentionProbes(files, () => {
    const json = corpusInProcess(['--format', 'json'])
    const terminal = corpusInProcess([])
    const exact = exactMentionFindings(json, expected)
    const says = expected.every(
      ([, , m, sug]) =>
        (m === undefined || terminal.stderr.includes(m)) &&
        (sug === undefined || terminal.stderr.includes(sug)),
    )
    let greenJson
    if (remedied !== undefined) {
      for (const [rel, text] of Object.entries(remedied)) {
        if (!isMentionProbe(rel))
          throw new Error(`a mention probe outside the probe folders: ${rel}`)
        if (text === null) rmSync(join(repoRoot, rel), { force: true })
        else
          writeFileSync(
            join(repoRoot, rel),
            titledProbe(rel, typeof text === 'function' ? text(json) : text),
          )
      }
      greenJson = corpusInProcess(['--format', 'json'])
    }
    const green =
      remedied === undefined || (greenJson.code === 0 && exactMentionFindings(greenJson, []))
    const more = extra === undefined ? true : extra({ json, terminal })
    return {
      ok: json.code === 1 && terminal.code === 1 && exact && says && green && more !== false,
      detail:
        `red → json exit ${json.code}, terminal exit ${terminal.code}; exact findings: ${exact}; ` +
        `terminal prints each: ${says}` +
        (remedied === undefined
          ? ''
          : `; remedy written in → exit ${String(greenJson.code)}, ` +
            `none of the rule's findings: ${green}`) +
        (extra === undefined ? '' : `; ${String(more)}`),
    }
  })
}

const PROBE_998 = `${MENTION_PROBE_REL}/0998-probe.md`
const PROBE_998_DONE = `${MENTION_PROBE_DONE_REL}/0998-probe.md`
const MENTION_ADR_016 = 'adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md'
const MENTION_ADR_017 = 'adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md'
/** ADR-016's link from a live probe, and from a done one, as the remedy should write it. */
const ADR_016_LIVE = `[ADR-016](../../../${MENTION_ADR_016})`
const ADR_016_DONE = `[ADR-016](../../../../${MENTION_ADR_016})`

/**
 * The link a finding's remedy names, read off the parsed finding, never the rendered stream: the
 * finding of this rule on `file` at `line`, or the first on `file`.
 */
const suggestedLink = (json, file, line) => {
  const v = violationsOf(json).find(
    (x) =>
      RECORD_MENTION_IDS.includes(x?.ruleId) &&
      String(x.file ?? '').includes(file) &&
      (line === undefined || x.line === line),
  )
  return /link it: (\[[^\]]+\]\([^)]+\))/i.exec(String(v?.suggestion ?? ''))?.[1]
}

/**
 * A mention of a record past ts-archunit's range, in prose and in a code span: each red, each remedy
 * saying it is eess's record and naming the link, the code span's saying to leave the span; both
 * links, written in as the findings gave them, are green (plan 0542, Phase 9: the remedy's branch for
 * a record past the range, and for inline code).
 */
function gateRecordMentionPlain() {
  // The probe record's body starts on line 7.
  const body = (prose, code) => `It names ${prose} in prose.\n\nAnd ${code} in code.`
  return mentionRedThenGreen({
    files: { [PROBE_998]: probeRecord(body('ADR-016', '`ADR-016`')) },
    expected: [
      [
        'corpus/record-mention-is-a-link',
        PROBE_998,
        '"ADR-016" is not a link',
        `Link it: ${ADR_016_LIVE}. ts-archunit's numbering never reached this number, so it is eess's record`,
      ],
      [
        'corpus/record-mention-is-a-link',
        PROBE_998,
        '"ADR-016" is in inline code, not a link',
        `Take it out of the code span and link it: ${ADR_016_LIVE}`,
      ],
    ],
    remedied: {
      [PROBE_998]: (json) =>
        probeRecord(
          body(
            suggestedLink(json, PROBE_998, 7) ?? 'nothing suggested',
            suggestedLink(json, PROBE_998, 9) ?? 'nothing suggested',
          ),
        ),
    },
  })
}

/**
 * A number naming no eess record, inside ts-archunit's range: the remedy says to write it in the
 * ts-archunit form, and that form written in is green. Past the range, the remedy says to correct it.
 * (That the written form is counted as skipped is `ts-archunit-skipped`'s to show.)
 */
function gateRecordMentionRemedyNoRecord() {
  return mentionRedThenGreen({
    files: { [PROBE_998]: probeRecord('It names bug 0016, and bug 9999.') },
    expected: [
      [
        'corpus/record-mention-is-a-link',
        PROBE_998,
        '"bug 0016" is not a link',
        'write it as "ts-archunit bug 0016"',
      ],
      [
        'corpus/record-mention-is-a-link',
        PROBE_998,
        '"bug 9999" is not a link',
        "ts-archunit's numbering never reached it: correct the number",
      ],
    ],
    remedied: { [PROBE_998]: probeRecord('It names ts-archunit bug 0016.') },
  })
}

/**
 * An eess record inside ts-archunit's range: the remedy names the link and the ts-archunit form as
 * the other choice; the link written in is green.
 */
function gateRecordMentionRemedyInRange() {
  return mentionRedThenGreen({
    files: { [PROBE_998]: probeRecord('It names ADR-009 in prose.') },
    expected: [
      [
        'corpus/record-mention-is-a-link',
        PROBE_998,
        '"ADR-009" is not a link',
        'If it means ts-archunit\'s record of that number instead, write "ts-archunit ADR-009"',
      ],
    ],
    remedied: {
      [PROBE_998]: (json) =>
        probeRecord(`It names ${suggestedLink(json, PROBE_998) ?? 'nothing suggested'} in prose.`),
    },
  })
}

/**
 * The rule reads a done folder: a closed record's mention is red, its remedy's link is relative to
 * the done folder, and that link written in is green.
 */
function gateRecordMentionDoneFolder() {
  return mentionRedThenGreen({
    files: { [PROBE_998_DONE]: probeRecord('It names ADR-016 in prose.', 'Fixed') },
    expected: [
      [
        'corpus/record-mention-is-a-link',
        PROBE_998_DONE,
        '"ADR-016" is not a link',
        `Link it: ${ADR_016_DONE}`,
      ],
    ],
    remedied: {
      [PROBE_998_DONE]: (json) =>
        probeRecord(
          `It names ${suggestedLink(json, PROBE_998_DONE) ?? 'nothing suggested'} in prose.`,
          'Fixed',
        ),
    },
  })
}

// Two causes in one run: a raw HTML block, and a link written in HTML, which the one HTML reader
// (plan 0580) must recognise through a quoted `>` (bug 0593), so an emptied `isLinkStart` reddens it.
// Its `<a>` is never closed in its paragraph: since bug 0601 a closed one is linked, not unread.
function gateRecordMentionUnread() {
  return mentionRedThenGreen({
    files: {
      [PROBE_998]: probeRecord(
        '<div>\nADR-016\n</div>\n\nSee <a title="a>b" href="./x.md">ADR-016 and no end.',
      ),
    },
    expected: [
      ['md/unread-mention', PROBE_998, 'raw HTML block'],
      ['md/unread-mention', PROBE_998, 'its paragraph never closes'],
      // The join's selection refuses on them (bug 0600); the gate reports that it did not run.
      ['corpus/record-mention-target', undefined, 'the record-mention join did not run'],
    ],
    // Cleared, the join runs again and the gate is green.
    remedied: { [PROBE_998]: () => probeRecord(`See ${ADR_016_LIVE} here.`) },
  })
}

// Bug 0600's gate check: a mention written after `ts-archunit` is skipped by the record-mention
// pattern, so `beLinked()` never reports one it cannot read; the skipped count's own receipt must,
// or a refusal would be a silent zero on a green gate.
function gateRecordMentionSkippedUnread() {
  return mentionRedThenGreen({
    files: { [PROBE_998]: probeRecord('<div>\nts-archunit ADR-003\n</div>') },
    expected: [['md/unread-mention', PROBE_998, 'raw HTML block']],
    remedied: { [PROBE_998]: () => probeRecord('ts-archunit ADR-003 in prose.') },
  })
}

const WAIVER_FORMS = {
  line: '// eess-exclude corpus/record-mention-is-a-link: probe',
  block:
    '<!-- eess-exclude-start corpus/record-mention-is-a-link: probe -->\n\nText.\n\n<!-- eess-exclude-end -->',
  html: '<!-- eess-exclude corpus/record-mention-is-a-link: probe -->',
  target: '<!-- eess-exclude corpus/record-mention-target: probe -->',
}
// The block form sits in a done folder: the ban reads every document, frozen ones included, since a
// waiver in a closed record would hide that file's mentions as well as a live one's. The target form
// waives the join, which takes no waiver either. The others stand over a line where the mention rule
// finds nothing, so that rule says of each as well that it waives nothing (ADR-028), in the done folder
// too; the join is this script's own check, no builder's, and says nothing of waivers.
function gateRecordMentionWaiver(form) {
  const probe = form === 'block' ? PROBE_998_DONE : PROBE_998
  const id = form === 'target' ? 'corpus/record-mention-target' : 'corpus/record-mention-is-a-link'
  return mentionRedThenGreen({
    files: { [probe]: probeRecord(WAIVER_FORMS[form], form === 'block' ? 'Fixed' : 'Draft') },
    expected: [
      ['corpus/record-mention-waiver', probe, `waives ${id}, which takes no waiver here`],
      ...(form === 'target'
        ? []
        : [[id, probe, `This waiver waives nothing: '${id}' has no finding`]]),
    ],
  })
}

/**
 * The switch itself, which a new probe cannot show: a mention every base would hold is still red. A
 * shared clone (no ref or worktree added to this repository), `origin` removed, `main` at this
 * checkout's `HEAD`, then a commit adding the probe and an empty commit after it, so `HEAD`, its
 * first parent and every merge base hold the mention and nothing is uncommitted. The base-era
 * judgement (a key may not hold more than its base) would count 1 against 1 here and pass, which
 * reds this row. `done` puts the probe in a done folder, which the rule reads too.
 */
function gateRecordMentionCommitted(done) {
  const clone = mkdtempSync(join(tmpdir(), 'nonvacuity-mention-clone-'))
  const probe = done ? PROBE_998_DONE : PROBE_998
  const git = (...args) =>
    gitIn(clone, ['-c', 'user.name=nonvacuity', '-c', 'user.email=nonvacuity@invalid', ...args])
  try {
    const head = gitIn(repoRoot, ['rev-parse', 'HEAD'])
    gitIn(repoRoot, ['clone', '-q', '--shared', '--no-checkout', repoRoot, clone])
    git('remote', 'remove', 'origin')
    git('checkout', '-q', '-B', 'main', head)
    mkdirSync(dirname(join(clone, probe)), { recursive: true })
    writeFileSync(
      join(clone, probe),
      titledProbe(probe, probeRecord('It names ADR-016 in prose.', done ? 'Fixed' : 'Draft')),
    )
    git('add', '-f', '--', probe)
    git('commit', '-q', '-m', 'a committed mention')
    git('commit', '-q', '--allow-empty', '-m', 'after it')
    // The premise, checked rather than assumed: the first parent holds the probe too.
    let inParent = true
    try {
      git('cat-file', '-e', `HEAD^:${probe}`)
    } catch {
      inParent = false
    }
    const dirty = git('status', '--porcelain', '--untracked-files=all', '--', 'work', 'adr', 'docs')
    const json = runCorpusScript(['--format', 'json'], { cwd: clone })
    const terminal = runCorpusScript([], { cwd: clone })
    const exact = exactMentionFindings(json, [
      ['corpus/record-mention-is-a-link', probe, '"ADR-016" is not a link'],
    ])
    return {
      ok:
        inParent &&
        dirty === '' &&
        json.code === 1 &&
        terminal.code === 1 &&
        exact &&
        terminal.stderr.includes('"ADR-016" is not a link'),
      detail:
        `committed in ${done ? 'a done folder' : 'a live folder'}, in HEAD's first parent too: ` +
        `${inParent}, tree clean: ${dirty === ''} → json exit ${json.code}, terminal exit ` +
        `${terminal.code}; exact findings: ${exact}`,
    }
  } finally {
    rmSync(clone, { recursive: true, force: true })
  }
}

/**
 * The target join's `preserveRelations`: a mention linked to another record is red, its remedy saying
 * where it opens and naming the record it names, by cause: past ts-archunit's range it says the
 * record is eess's, inside it it offers the ts-archunit form too. Those links written in are green.
 */
function gateRecordMentionTargetCrossed() {
  const adr009 = '[ADR-009](../../../adr/009-agent-first-failure-surfaces.md)'
  return mentionRedThenGreen({
    files: {
      [PROBE_998]: probeRecord(
        `It names [ADR-016](../../../${MENTION_ADR_017}).\n\nAnd [ADR-009](../../../${MENTION_ADR_017}).`,
      ),
    },
    expected: [
      [
        'corpus/record-mention-target',
        PROBE_998,
        `relates to "${MENTION_ADR_017}"`,
        `It opens ${MENTION_ADR_017}. Link it to the record it names: ${ADR_016_LIVE}. ts-archunit's numbering never reached this number, so it is eess's record.`,
      ],
      [
        'corpus/record-mention-target',
        PROBE_998,
        `relates to "${MENTION_ADR_017}"`,
        `Link it to the record it names: ${adr009}. If it means ts-archunit's record of that number instead, write "ts-archunit ADR-009" as text`,
      ],
    ],
    remedied: { [PROBE_998]: probeRecord(`It names ${ADR_016_LIVE}.\n\nAnd ${adr009}.`) },
  })
}

/**
 * The target join's `beComplete`, which `preserveRelations` cannot stand in for (a mention with no
 * record to pair has no relation to compare): a mention linked to another site, one linked to
 * ts-archunit on GitHub (which only this repository's own URL may stand in for), and two naming no
 * eess record, inside and past ts-archunit's range, are each red with the remedy for its cause.
 * Green, the first is linked to this repository on GitHub, which the join reads as the file it
 * names, the second is written in the ts-archunit form, and the two with no record are gone.
 */
function gateRecordMentionTargetElsewhere() {
  const tsArchunitUrl = 'https://github.com/nielspeter/ts-archunit/blob/main/adr/009-x.md'
  return mentionRedThenGreen({
    files: {
      [PROBE_998]: probeRecord(
        `It names [ADR-016](https://example.com/x).\n\nAnd [ADR-009](${tsArchunitUrl}).\n\n` +
          'And [bug 9999](./0998-probe.md), and [bug 0016](./0998-probe.md).',
      ),
    },
    expected: [
      [
        'corpus/record-mention-target',
        PROBE_998,
        'has no matching record',
        `It opens https://example.com/x, which is no eess record. Link it to the record it names: ${ADR_016_LIVE}. ts-archunit's numbering never reached this number, so it is eess's record.`,
      ],
      [
        'corpus/record-mention-target',
        PROBE_998,
        'has no matching record',
        `It opens ${tsArchunitUrl}, which is no eess record. Link it to the record it names: [ADR-009](../../../adr/009-agent-first-failure-surfaces.md). If it means ts-archunit's record of that number instead, write "ts-archunit ADR-009" as text`,
      ],
      [
        'corpus/record-mention-target',
        PROBE_998,
        'has no matching record',
        "No eess record has this number, and ts-archunit's numbering never reached it",
      ],
      [
        'corpus/record-mention-target',
        PROBE_998,
        'has no matching record',
        'No eess record has this number: if it is ts-archunit\'s record, write "ts-archunit bug 0016" as text',
      ],
    ],
    remedied: {
      [PROBE_998]: probeRecord(
        `It names [ADR-016](https://github.com/nielspeter/eess/blob/main/${MENTION_ADR_016}).\n\n` +
          'And ts-archunit ADR-009.',
      ),
    },
  })
}

/**
 * Two records with one key (`0996-` and `996-`): a mention of the number names neither, so the gate
 * says so, and the mention's remedy says the two share it rather than guessing a link to one. One of
 * them removed and the mention linked to the other, green.
 */
function gateRecordMentionKeyShared() {
  const a = `${MENTION_PROBE_REL}/0996-a.md`
  const b = `${MENTION_PROBE_REL}/996-b.md`
  return mentionRedThenGreen({
    files: {
      [a]: probeRecord('One of two.'),
      [b]: probeRecord('The other.'),
      [PROBE_998]: probeRecord('It names bug 0996.'),
    },
    expected: [
      ['corpus/record-mention-key-shared', a, 'are both the record bug:996'],
      [
        'corpus/record-mention-is-a-link',
        PROBE_998,
        '"bug 0996" is not a link',
        'Two records share this number (',
      ],
    ],
    remedied: { [b]: null, [PROBE_998]: probeRecord('It names [bug 0996](./0996-a.md).') },
    // A guess would name one of the two: the remedy offers no link at all.
    extra: ({ json }) => {
      const v = violationsOf(json).find(
        (x) =>
          x?.ruleId === 'corpus/record-mention-is-a-link' &&
          String(x.file ?? '').includes(PROBE_998),
      )
      return v !== undefined && !String(v.suggestion ?? '').includes('Link it:')
        ? 'the remedy offers no link'
        : false
    },
  })
}

/**
 * A board row whose link text is its target's whole title quotes another record because the title
 * does, so it is not judged: green. The same row with the text a strict part of the title is judged,
 * and red, so the exemption is not a part of the title. (That a text running past the title is
 * judged too is the predicate's own test, `packages/md/tests/builders/mentions.test.ts`.)
 */
function gateRecordMentionTargetTitleLink() {
  const target = `${MENTION_PROBE_REL}/0997-probe.md`
  // The title links its own mention, as this repository's titles do, and is compared as text.
  const titled = `# Bug 0997: the probe quotes ${ADR_016_LIVE}\n\n## Status\n\n- **State:** Draft — a non-vacuity probe\n`
  const row = (text) => probeRecord(`See [0997 — ${text}](./0997-probe.md).`)
  const exempt = withMentionProbes(
    { [target]: titled, [PROBE_998]: row('the probe quotes ADR-016') },
    () => corpusInProcess(['--format', 'json']),
  )
  const exemptGreen = exempt.code === 0 && exactMentionFindings(exempt, [])
  const judged = mentionRedThenGreen({
    files: { [target]: titled, [PROBE_998]: row('probe quotes ADR-016') },
    expected: [
      [
        'corpus/record-mention-target',
        PROBE_998,
        `relates to "${target}"`,
        `Link it to the record it names: ${ADR_016_LIVE}`,
      ],
    ],
  })
  return {
    ok: exemptGreen && judged.ok,
    detail: `the title link → exit ${exempt.code}, green: ${exemptGreen} · the text a part of the title: ${judged.detail}`,
  }
}

/**
 * An empty mention side is red, never a pass (`.expectNonEmpty()`). A copy of the real script whose
 * join selects the mentions outside a link, of which the corpus at zero holds none: its one finding
 * of the rule is the empty side, named. Run as a copy, as `corpus/frozen-scope` is, since emptying
 * a real corpus of linked mentions trips the dead-root and dead-frozen-glob refusals first.
 */
function gateRecordMentionTargetEmpty() {
  const original = readFileSync(join(repoRoot, 'scripts', 'check-corpus.mjs'), 'utf8')
  const mutated = original.replace('.satisfy(areLinked())', '.satisfy(not(areLinked()))')
  if (mutated === original)
    return {
      ok: false,
      detail:
        'target-empty: the join no longer selects with `.satisfy(areLinked())`, so the copy would ' +
        'run the pristine join and call the empty side covered',
    }
  const script = join(repoRoot, 'scripts', '__nonvacuity_probe_empty_join__.mjs')
  const json = withProbe(script, mutated, () =>
    spawnSync(process.execPath, [script, '--format', 'json'], {
      cwd: repoRoot,
      encoding: 'utf8',
      maxBuffer: 256 * 1024 * 1024,
    }),
  )
  const r = {
    code: json.status ?? 2,
    out: json.stdout ?? '',
    stdout: json.stdout ?? '',
    stderr: json.stderr ?? '',
  }
  const exact = exactMentionFindings(r, [
    [
      'corpus/record-mention-target',
      undefined,
      'declared .expectNonEmpty() but examined zero units',
    ],
  ])
  return {
    ok: r.code === 1 && exact,
    detail: `the join's left side emptied → json exit ${r.code}; exactly the empty-side finding: ${exact}`,
  }
}

// --- Gate: corpus/record-number-in-title (plan 0556) ---
// The production `scripts/check-corpus.mjs` with one probe record under `work/bugs/`, a lane the rule
// reads: a title naming another number (P4), and a file name holding no number (P1, so a misnamed
// record is a finding, not dropped from the selection). Each asserts the finding by id, file and
// message on both exits; the probe folder is removed whatever happens.
const TITLE_PROBE_DIR = join(repoRoot, 'work', 'bugs', '__nonvacuity_probe_title__')
const TITLE_PROBE_REL = 'work/bugs/__nonvacuity_probe_title__'
// Outside every title lane: a numbered record there is `corpus/record-number-in-title-lanes`' finding.
const LANE_PROBE_DIR = join(repoRoot, 'work', '__nonvacuity_probe_title_lane__')
const LANE_PROBE_REL = 'work/__nonvacuity_probe_title_lane__'

function gateRecordNumberInTitle(
  name,
  text,
  message,
  { dir = TITLE_PROBE_DIR, relDir = TITLE_PROBE_REL, id = 'corpus/record-number-in-title' } = {},
) {
  const rel = `${relDir}/${name}`
  try {
    mkdirSync(dir, { recursive: true })
    writeFileSync(join(repoRoot, rel), text)
    const json = corpusInProcess(['--format', 'json'])
    const terminal = corpusInProcess([])
    const fired =
      firedOn(json, id, rel) &&
      violationsOf(json).some(
        (v) =>
          v?.ruleId === id &&
          String(v.file ?? '').includes(rel) &&
          String(v.message ?? '').includes(message),
      )
    const says = terminal.stderr.includes(message)
    return {
      ok: json.code === 1 && terminal.code === 1 && fired && says,
      detail: `${name} → json exit ${json.code}, terminal exit ${terminal.code}; the finding by id, file and message: ${fired}; printed: ${says}`,
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

// --- Plan 0542, Phase 1: the gate's two narrowings, each shown to narrow only what it names ---

const PROBE_997 = `${MENTION_PROBE_REL}/0997-probe.md`
const PROBE_996 = `${MENTION_PROBE_REL}/0996-probe.md`
/** One mention per alternative of the pattern, each inside ts-archunit's range for its kind. */
const EACH_ALTERNATIVE = ['bug 0011', 'plans 0069', 'spike 0001', 'proposal 019', 'ADR-008']
/** The same alternatives, each one past ts-archunit's range (80 bugs, 106 plans, 69 spikes, 28 proposals, 10 ADRs). */
const PAST_RANGE = ['bug 0081', 'plans 0107', 'spike 0070', 'proposal 029', 'ADR-011']
const skippedCount = (r) => {
  const m = /(\d+) skipped after ts-archunit/.exec(r.stderr)
  return m === null ? undefined : Number(m[1])
}

/**
 * A number in ts-archunit's range written after `ts-archunit` or `ts-archunit's` is not judged, for
 * every alternative of the pattern, while the same text without it is red: a lookbehind on one
 * alternative only, or on none, reds this row. The summary's skipped count rises by exactly the ten
 * written, against a run without the probes, so a count wired to nothing reds it too. A number one
 * past the range, after either form, is red (Phase 9): a skip that ignored the range reds the row.
 */
function gateRecordMentionTsArchunit() {
  const before = skippedCount(corpusInProcess([]))
  const forms = (list) => list.map((m) => `ts-archunit ${m} and ts-archunit's ${m}.`).join('\n\n')
  return mentionRedThenGreen({
    files: {
      [PROBE_998]: probeRecord(forms(EACH_ALTERNATIVE)),
      [PROBE_997]: probeRecord(EACH_ALTERNATIVE.map((m) => `It names ${m}.`).join('\n\n')),
      [PROBE_996]: probeRecord(forms(PAST_RANGE)),
    },
    expected: [
      ...EACH_ALTERNATIVE.map((m) => [
        'corpus/record-mention-is-a-link',
        PROBE_997,
        `"${m}" is not a link`,
      ]),
      ...PAST_RANGE.flatMap((m) => [
        ['corpus/record-mention-is-a-link', PROBE_996, `"${m}" is not a link`],
        ['corpus/record-mention-is-a-link', PROBE_996, `"${m}" is not a link`],
      ]),
    ],
    extra: ({ terminal }) => {
      const after = skippedCount(terminal)
      return before !== undefined && after === before + 10
        ? `skipped ${String(before)} → ${String(after)}`
        : false
    },
  })
}

/**
 * The left-out list, in a shared clone, so no tracked file here is touched:
 *  1. a control run at `HEAD`: no left-out finding, and the summary's skipped count;
 *  2. a commit rewriting a link destination in a listed file, as `/close` repairs a link after a
 *     move: still no finding of the rule, since destinations are not hashed (a pin that hashed them,
 *     or one that ignored everything, is told apart by step 3 and this step together);
 *  3. a commit appending a mention, and one written after `ts-archunit`, to another listed file:
 *     not counted, the skipped count unmoved (the count leaves the list out too), and red as a
 *     changed pin; the same text in a new file beside the listed ones and in one inside spike
 *     0001's folder, each counted; a listed file deleted, red as missing.
 * The exit codes prove nothing alone (the deletion breaks inbound links): the exact sets and the
 * terminal's text do.
 */
function gateRecordMentionLeftOut() {
  const clone = mkdtempSync(join(tmpdir(), 'nonvacuity-mention-clone-'))
  const git = (...args) =>
    gitIn(clone, ['-c', 'user.name=nonvacuity', '-c', 'user.email=nonvacuity@invalid', ...args])
  const repaired = 'work/bugs/fixed/0198-no-migration-path-from-ts-archunit.md'
  const listed = 'work/plans/completed/0071-ts-archunit-parity.md'
  const beside = 'work/plans/completed/__nonvacuity_probe_mention__.md'
  const inFolder = 'work/spikes/0001-eess-over-ts-archunit/__nonvacuity_probe_mention__.md'
  const gone = 'work/fold-audit-2026-08-19.md'
  const text = '# Probe\n\nIt names bug 0338 in prose.\n'
  const read = (rel) => readFileSync(join(clone, rel), 'utf8')
  try {
    const head = gitIn(repoRoot, ['rev-parse', 'HEAD'])
    gitIn(repoRoot, ['clone', '-q', '--shared', '--no-checkout', repoRoot, clone])
    git('remote', 'remove', 'origin')
    git('checkout', '-q', '-B', 'main', head)
    git('switch', '-q', '-c', 'probe')
    const control = runCorpusScript([], { cwd: clone })
    const before = skippedCount(control)
    const quiet = !control.stderr.includes('the record-mention rule leaves out')

    const original = read(repaired)
    writeFileSync(join(clone, repaired), original.replace(/\]\(([^)\n]+)\)/, ']($1#moved)'))
    const rewritten = read(repaired) !== original
    git('commit', '-q', '-am', 'a repaired link')
    const afterRepair = runCorpusScript(['--format', 'json'], { cwd: clone })
    const repairQuiet = rewritten && exactMentionFindings(afterRepair, [])

    writeFileSync(
      join(clone, listed),
      `${read(listed)}\nIt names bug 0338 in prose, and ts-archunit bug 0011.\n`,
    )
    writeFileSync(join(clone, beside), text)
    writeFileSync(join(clone, inFolder), text)
    git('add', '-f', '--', listed, beside, inFolder)
    git('rm', '-q', '--', gone)
    git('commit', '-q', '-m', 'probe')
    const json = runCorpusScript(['--format', 'json'], { cwd: clone })
    const terminal = runCorpusScript([], { cwd: clone })
    const expected = [
      ['corpus/record-mention-left-out', listed, 'whose text changed since it was pinned'],
      ['corpus/record-mention-left-out', gone, 'which names no file'],
      ['corpus/record-mention-is-a-link', beside, '"bug 0338" is not a link'],
      ['corpus/record-mention-is-a-link', inFolder, '"bug 0338" is not a link'],
    ]
    const exact = exactMentionFindings(json, expected)
    const says = expected.every(([, , m]) => terminal.stderr.includes(m))
    const skippedHeld = before !== undefined && skippedCount(terminal) === before
    return {
      ok:
        quiet &&
        repairQuiet &&
        exact &&
        says &&
        skippedHeld &&
        json.code === 1 &&
        terminal.code === 1,
      detail:
        `control at HEAD: no left-out finding: ${quiet}; a link destination rewritten: no finding ` +
        `of the rule: ${repairQuiet}; then → json exit ${json.code}, exact findings (changed, ` +
        `missing, two beside): ${exact}; terminal exit ${terminal.code} prints each: ${says}; ` +
        `skipped count held at ${String(before)}: ${skippedHeld}`,
    }
  } finally {
    rmSync(clone, { recursive: true, force: true })
  }
}

const CORPUS_PROBE_LINK_MD =
  '# Non-vacuity probe\n\nSee the [missing page](./__nonvacuity_does_not_exist__.md).\n'

function gateCorpusLinksSite() {
  return gateCorpusProbe(
    PROBE_CORPUS_LINK_SITE,
    CORPUS_PROBE_LINK_MD,
    'corpus/broken-links',
    'docs/__nonvacuity_probe_site__.md',
  )
}

// Plan 0580 Phase 2: links() reads an `href` in raw HTML and reports one it cannot read. One probe,
// one run, three sites, each asserted by its own message, so each half of the reader reds alone: a
// readable broken `href` in an HTML block (the `html` node reader), an `<a>` micromark left as text
// for an unquoted `/` (the inline scan), and a tag its block never closes (the unfinished cause).
const CORPUS_PROBE_HTML_LINKS_MD = [
  '# Non-vacuity probe',
  '',
  '<div>',
  '<a href="./__nonvacuity_html_gone__.md">gone</a>',
  '</div>',
  '',
  'See <a href=./__nonvacuity_unquoted__.md title=a/b>x</a> here.',
  '',
  '<div>',
  '<a href="./__nonvacuity_open__.md>x</a>',
  '</div>',
  '',
].join('\n')

function gateCorpusHtmlLinks() {
  const { json } = withProbe(PROBE_CORPUS_LINK_SITE, CORPUS_PROBE_HTML_LINKS_MD, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const probe = '__nonvacuity_probe_site__'
  const sites = {
    read: firedNamingPayload(json, 'corpus/broken-links', probe, '__nonvacuity_html_gone__'),
    unquoted: firedNamingPayload(json, 'md/unread-link', probe, 'reads its tag as text'),
    unterminated: firedNamingPayload(json, 'md/unread-link', probe, 'never closes'),
  }
  const ok = json.code === 1 && Object.values(sites).every(Boolean)
  return {
    ok,
    detail:
      `bad → json exit ${json.code}; ` +
      Object.entries(sites)
        .map(([k, v]) => `${k}: ${v ? 'fired' : 'MISSING'}`)
        .join(' · '),
  }
}

// Bug 0136: a fragment judged under the linking document's renderer's rule. The probe's heading is
// `A document's shape`: GitHub's slug `a-documents-shape`, VitePress's `a-document-s-shape`. The site
// probe links GitHub's form, dead under VitePress's rule; the repo probe links, across documents,
// a name no heading of `work/bugs/BUGS.md` has.
const CORPUS_PROBE_FRAGMENT_SITE_MD =
  "# Non-vacuity probe\n\n## A document's shape\n\nSee [it](#a-documents-shape).\n"
const CORPUS_PROBE_FRAGMENT_REPO_MD =
  '# Non-vacuity probe\n\nSee [the board](./BUGS.md#__nonvacuity_no_such_anchor__).\n'

function gateCorpusFragment(region) {
  const [path, content, file, payload] =
    region === 'site'
      ? [
          PROBE_CORPUS_LINK_SITE,
          CORPUS_PROBE_FRAGMENT_SITE_MD,
          '__nonvacuity_probe_site__',
          '"#a-documents-shape" is no heading or anchor in this document under the VitePress anchor rule',
        ]
      : [
          PROBE_CORPUS_LINK_REPO,
          CORPUS_PROBE_FRAGMENT_REPO_MD,
          '__nonvacuity_probe_repo__',
          '"#__nonvacuity_no_such_anchor__" is no heading or anchor in work/bugs/BUGS.md under the GitHub anchor rule',
        ]
  const { json } = withProbe(path, content, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const fired = firedNamingPayload(json, 'corpus/broken-links', file, payload)
  return {
    ok: json.code === 1 && fired,
    detail: `bad → json exit ${json.code}; ${region} fragment: ${fired ? 'fired' : 'MISSING'}`,
  }
}

const CORPUS_PROBE_FRAGMENT_REACH_MD = [
  '# Non-vacuity probe',
  '',
  'See [the readme](../../README.md#__nonvacuity_no_such_anchor__).',
  '',
  'See [the manifest line](../../package.json#L999999).',
  '',
  'See [the dialect](../../packages/md/#__nonvacuity_no_such_page_anchor__).',
  '',
  'See [the manifest](../../package.json#__nonvacuity_section__).',
  '',
].join('\n')

const FRAGMENT_REACH_PAYLOADS = [
  [
    'unloaded',
    'corpus/broken-links',
    '"#__nonvacuity_no_such_anchor__" is no heading or anchor in README.md under the GitHub anchor rule',
  ],
  ['line', 'corpus/broken-links', '"#L999999" is past the end of package.json'],
  [
    'directory',
    'corpus/broken-links',
    'is no heading or anchor in the page of packages/md/ under the GitHub anchor rule',
  ],
  [
    'not-judged',
    'md/fragment-not-judged',
    'the fragment of 1 link into package.json is not judged',
  ],
]

function gateCorpusFragmentReach() {
  const { json, terminal } = withProbe(
    PROBE_CORPUS_LINK_REPO,
    CORPUS_PROBE_FRAGMENT_REACH_MD,
    () => ({
      json: corpusInProcess(['--format', 'json']),
      terminal: corpusInProcess([]),
    }),
  )
  const sites = Object.fromEntries(
    FRAGMENT_REACH_PAYLOADS.map(([k, rule, payload]) => [
      k,
      firedNamingPayload(json, rule, '__nonvacuity_probe_repo__', payload),
    ]),
  )
  sites.summary = terminal.stderr.includes('1 not judged')
  const ok = json.code === 1 && terminal.code === 1 && Object.values(sites).every(Boolean)
  return {
    ok,
    detail:
      `bad → json exit ${json.code}, terminal exit ${terminal.code}; ` +
      Object.entries(sites)
        .map(([k, v]) => `${k}: ${v ? 'fired' : 'MISSING'}`)
        .join(' · '),
  }
}

// The other half of the same split — `broken` unions two independently
// filtered spreads (`scripts/check-corpus.mjs:115-118`), so a probe in only
// one region cannot prove the other branch is wired. Two rows, not one,
// mirroring the `corpus/ledger/*` precedent for a single fixture proving
// several rules. Known limitation, not a hole: this fragment can tell "site
// probe's violation is present" from "repo-native probe's violation is
// present," but not which *spread* caught it — a corrupted `isRepoNativeLink`
// that misroutes without dropping anything would leave both rows green,
// caught instead by the separate `corpus/link-routing` gate, which asserts
// the classifier directly.
function gateCorpusLinksRepoNative() {
  return gateCorpusProbe(
    PROBE_CORPUS_LINK_REPO,
    CORPUS_PROBE_LINK_MD,
    'corpus/broken-links',
    'work/bugs/__nonvacuity_probe_repo__.md',
  )
}

/**
 * The AMBIGUOUS pointer class, which `corpus/pointers-resolve` gained in bug 0254.
 *
 * A separate row from `corpus/pointers` above, for the reason this harness's own
 * comments keep restating: `gateCoverage()` asserts per rule id, so a new class
 * inside an already-covered id is invisible to it. This one is more invisible
 * than most — before 0254 the ambiguous branch `return []`-ed, so the class
 * produced no violation at all while still counting toward the caller's
 * denominator, and every corpus row stayed green.
 *
 * Asserts the MESSAGE, not just that the id fired: `corpus/pointers` already
 * proves the id can red. What this proves is that an ambiguous pointer reds *as
 * ambiguous* — a regression that classified it back into `broken` would lose the
 * candidate list and the remedy with it, and would satisfy a bare `firedOn`.
 *
 * `rule-builder.ts` is deliberately chosen: it exists in both `packages/core/src`
 * and `packages/ts/src/core`, so the probe is ambiguous by construction rather
 * than by a coincidence of today's file tree.
 */
/**
 * An exclusion directive that cannot apply is reported (bug 0255).
 *
 * The directive below is well-formed, correctly spelled, names a real rule id —
 * and sits inside a GFM table cell, where the next-line scope can never reach
 * the pointer beside it. Before the fix the author saw the violation still
 * firing and nothing else at all.
 *
 * This asserts the DIAGNOSTIC, and separately that the violation still fires.
 * Both halves matter: a change that made the in-cell directive actually suppress
 * would remove the violation and satisfy a diagnostic-only check by accident,
 * and one that dropped the diagnostic would satisfy a violation-only check. The
 * pair is what pins the behaviour.
 *
 * `firedOn` cannot express this — the report is a stderr line, not a violation —
 * so this reads the terminal run's stderr directly.
 *
 * (The doc block above belongs to `gateCorpusInertExclusion`, which follows the
 * two lane fixtures below. Review caught it documenting the wrong function after
 * the lane fixtures were inserted between a comment and its subject.)
 */
/**
 * The Lanes table lists every directory under `work/` (bug 0108).
 *
 * Forward direction: a lane the map does not mention. This is the one that
 * actually happened — the table listed `plans/` alone while `bugs/`,
 * `proposals/` and `spikes/` existed, and nothing noticed for a month.
 */
function gateCorpusLaneMissingRow() {
  const { json } = withProbeDir(
    PROBE_LANE_DIR,
    PROBE_LANE_FILE,
    '# a lane the map does not list\n',
    () => ({
      json: corpusInProcess(['--format', 'json']),
    }),
  )
  const ok = json.code === 1 && firedOn(json, 'corpus/lanes-match-directories', 'work/README.md')
  return {
    ok,
    detail: `unlisted lane → json exit ${json.code} (corpus/lanes-match-directories, forward)`,
  }
}

/**
 * The other direction: a row naming a directory that is not there.
 *
 * Mutates the real `work/README.md` and restores it, because the fault IS a row
 * in that file and no probe document can stand in for it — the rule reads one
 * named table in one named document.
 */
function gateCorpusLaneRowUnresolved() {
  const readme = join(repoRoot, 'work', 'README.md')
  // Injected INTO the table, not prepended to the file: `matchTableRows` reads a
  // GFM table, and a row above the document's first heading is just a paragraph.
  // `withMutatedFile` prepends, which is why this uses the rewrite form — and it
  // throws on a no-op rewrite, so a table whose shape drifts fails loudly here
  // instead of quietly testing nothing.
  const rewrite = (text) =>
    text.replace(
      /^\| \[`spikes\/`\]/m,
      '| [`__nonvacuity_probe_ghost__/`](./x) | probe | none | none |\n| [`spikes/`]',
    )
  const { json } = withRewrittenFile(readme, rewrite, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok = json.code === 1 && firedOn(json, 'corpus/lanes-match-directories', 'work/README.md')
  return {
    ok,
    detail: `row for an absent lane → json exit ${json.code} (corpus/lanes-match-directories, reverse)`,
  }
}

/**
 * The decoy table (bug 0108, found in review).
 *
 * The first version of this rule matched table rows WITHOUT a `section:` scope,
 * and `rows()` draws from every matching table. Review measured the hole: empty
 * the Lanes table, put a decoy table carrying a `Lane` column anywhere else in
 * the document, and the gate printed `4 row(s) · 4 directories · ✓ the map lists
 * every lane` over a map listing nothing — exit 0. The board rule two hundred
 * lines above had already had the identical hole measured and closed with
 * `section: /^Board$/`; this rule reproduced it.
 *
 * This asserts the RUNG, not just the red: with the section scope in place the
 * decoy contributes nothing, so the correspondence sees zero rows and the
 * `corpus/lane-table-unreadable` guard must name the unreadable table. A
 * regression that dropped `section:` would go green here (the decoy would
 * satisfy the join), and one that dropped the vacuity rung would red with four
 * `lanes-match-directories` findings blaming the directories instead — so the
 * fixture pins both halves, and the id it asserts is the one that distinguishes
 * them.
 */
function gateCorpusLaneDecoyTable() {
  const readme = join(repoRoot, 'work', 'README.md')
  // Strip every lane row, then append a decoy table under its own heading.
  const rewrite = (text) => {
    const gutted = text.replace(/^\| \[`[a-z]+\/`\].*\n/gm, '')
    return `${gutted}\n## __nonvacuity_probe_scratch__\n\n| Lane | Note |\n| ---- | ---- |\n| plans | x |\n| bugs | x |\n| proposals | x |\n| spikes | x |\n`
  }
  const { json } = withRewrittenFile(readme, rewrite, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const namedTheInstrument = firedOn(json, 'corpus/lane-table-unreadable', 'work/README.md')
  // The decoy must NOT have been read as the map: if it had, the join would be
  // satisfied and this id would never fire.
  const blamedNoDirectory = !firedOn(json, 'corpus/lanes-match-directories', 'work/README.md')
  const ok = json.code === 1 && namedTheInstrument && blamedNoDirectory
  return {
    ok,
    detail:
      `decoy Lane table + emptied map → json exit ${json.code}, ` +
      `named the unreadable table: ${namedTheInstrument}, blamed no directory: ${blamedNoDirectory}`,
  }
}

/**
 * Plan 0235's TOP success criterion, and the one the whole ADR exists for.
 *
 * Plant a `continue` at the top of ONE of `check-corpus.mjs`'s checks — one, not
 * all of them — and the production script must exit non-zero naming the
 * emitter's finding. This is the field failure proposal 009 records, in the
 * shape it actually took: "a counter that fell from 38 compared against 0" with
 * `✓ 0 violations` printed above it.
 *
 * **Why one check and not an emptied corpus.** An emptied corpus fires the
 * terminal's own `sourceEmpty` under a different rule id and proves nothing
 * about the emitter. An emptied iterable does not discriminate WHERE the count
 * was taken. Only a single check going quiet while the others stay healthy
 * separates "the merge is fail-closed per member" from "the sum happened to be
 * zero" — and against the hand-summed denominator this script used before plan
 * 0235, this criterion could not fail at all.
 *
 * The links check is the subject deliberately: it has no vacuity rung of its
 * own, so nothing but the merge can catch it. Sabotaging the lanes check
 * instead proves less — that one reports its own `corpus/lane-table-unreadable`
 * before the emitter is ever consulted.
 */
function gateCorpusOneDeadCheck() {
  const script = join(repoRoot, 'scripts', 'check-corpus.mjs')
  // The honest mistake, per ADR-014 §2: the loop reaches its assertion zero
  // times while everything it would have examined is still loaded.
  const rewrite = (text) =>
    // Indented since plan 0662 wrapped the gate's body in a function.
    text.replace(
      /^(\s*)const linksChecked = .*$/m,
      '$1const linksChecked = 0 // non-vacuity probe: this check examines nothing',
    )
  const { json, terminal } = withRewrittenFile(script, rewrite, () => ({
    json: corpusInProcess(['--format', 'json']),
    terminal: corpusInProcess([]),
  }))
  const named = terminal.stderr.includes('emitter/pass-without-evidence')
  // The other checks must still have examined real units — otherwise this proves
  // only that an all-zero corpus reds, which is a different and weaker claim.
  const othersHealthy = /across \d+ checks/.test(terminal.stderr)
  const ok = json.code === 1 && terminal.code === 1 && named && othersHealthy
  return {
    ok,
    detail:
      `one dead check among healthy ones \u2192 json exit ${json.code}, terminal exit ${terminal.code}, ` +
      `named emitter/pass-without-evidence: ${named}, others still examined: ${othersHealthy}`,
  }
}

/**
 * Plan 0468: `check:corpus` reads every live plan's and bug's State with `fields()` and the lane's
 * words, one rule and one id per lane. Each row plants a probe record, runs the gate's machine-
 * readable path, and requires the finding by id, file and message, so `rule-id coverage` sees the id
 * asserted. Three probes: a misspelt bug State; a plan carrying a bug's word (`Fixed`), which proves
 * the lanes' vocabularies stay apart; and a bug whose State is a heading, a form the rule does not
 * read.
 */
function gateCorpusStateProbe(lane, file, lines, ruleId, payload) {
  const probe = join(repoRoot, 'work', lane, file)
  const r = withProbe(probe, [...lines, ''].join('\n'), () => corpusInProcess(['--format', 'json']))
  const named = firedNamingPayload(r, ruleId, file, payload)
  return {
    ok: r.code === 1 && named,
    detail: `${file} → exit ${r.code}, ${ruleId} naming "${payload}": ${named}`,
  }
}

const STATE_PROBE_HEAD = ['# A probe', '', '## Status', '']

/**
 * ADR-014's "every hand-assembled check supplies evidence", on `check:ledger`'s
 * DEFAULT path — the path the row names, and the one that had no emitter on it
 * before plan 0263 Phase 1.
 *
 * **The probe severs the rule, not the denominator.** It empties
 * `honestyAtClose`'s result — the preset this gate exists to run, over every
 * record — so the member's own receipt reports zero examined while the corpus is
 * untouched. The phase's FIRST attempt zeroed a denominator instead, which is
 * why it could sabotage only the one member whose count was already sourced
 * correctly; measured then, of nine checks across the two gates, one reddened
 * when its own check died.
 */
function gateLedgerDeadCheck() {
  const script = join(repoRoot, 'scripts', 'check-ledger.mjs')
  const rewrite = (text) =>
    text.replace(
      /^ {2}const violations = honestyAtClose\(c, \{ \.\.\.opts, report: 'return' \}\)$/m,
      '  const violations = collectResult([], { examined: 0 }) // non-vacuity probe: ran, examined nothing',
    )
  const { json, terminal } = withRewrittenFile(script, rewrite, () => ({
    json: sh(process.execPath, [join('scripts', 'check-ledger.mjs'), '--format', 'json']),
    terminal: sh(process.execPath, [join('scripts', 'check-ledger.mjs')]),
  }))
  const named = firedOn(json, 'emitter/pass-without-evidence')
  const terminalNamed = terminal.stderr.includes('emitter/pass-without-evidence')
  // The other checks must still have examined REAL units. A non-zero capture is
  // required: `0 scanned · 0 with a readable State` satisfies a bare `\d+`, so
  // the old form could not tell "others healthy" from "others also dead".
  const othersHealthy = /[1-9]\d* scanned · [1-9]\d* with a readable State/.test(terminal.stderr)
  return {
    ok: json.code === 1 && terminal.code === 1 && named && terminalNamed && othersHealthy,
    detail:
      `one dead check among healthy ones \u2192 json exit ${json.code}, terminal exit ${terminal.code}, ` +
      `named emitter/pass-without-evidence: ${named && terminalNamed}, others still scanned: ${othersHealthy}`,
  }
}

/**
 * Plan 0454: this repository declares `[~]` open on its bugs lane. A closed bug holding one
 * undisposed `[~]` must red `check:ledger` as a silent open box. That pins the declared STATE, not
 * only its presence: declared `'done'`, the probe would be a closed box and this row would go green.
 * Removing the declaration is the other direction, run as a sabotage row (it edits a tracked script).
 */
function gateLedgerTildeIsOpen() {
  const probe = join(repoRoot, 'work', 'bugs', 'fixed', '__nonvacuity_probe_tilde.md')
  const text = [
    '# Bug 9999: a probe',
    '',
    '## Status',
    '',
    '- **State:** Fixed',
    '',
    '## Verification',
    '',
    '- [~] half done, and nobody said what happened to the rest',
    '',
    'Deferred: none',
    '',
  ].join('\n')
  const r = withProbe(probe, text, () =>
    sh(process.execPath, [join('scripts', 'check-ledger.mjs')]),
  )
  const named = r.stderr
    .split('\n')
    .some(
      (l) => l.includes('__nonvacuity_probe_tilde.md:9') && l.includes('ledger/silent-open-box'),
    )
  return {
    ok: r.code === 1 && named,
    detail: `a closed bug with an undisposed [~] → exit ${r.code}, silent-open-box at its line: ${named}`,
  }
}

/**
 * Plan 0481: `check:ledger` requires every document under `work/` to be claimed by one selection.
 * A probe page in a folder no lane claims and `UNLANED` does not declare must red the first rule at
 * its path. The probe holds no `State:` line, so `findUncoveredLanes` (records only) stays quiet on
 * it: this row proves the rule, not the older check.
 */
const UNCLAIMED_PROBE_DIR = join(repoRoot, 'work', '__nonvacuity_probe_unclaimed')
const UNCLAIMED_PROBE = join(UNCLAIMED_PROBE_DIR, 'notes.md')

function gateLedgerUnclaimed() {
  const r = withProbeDir(
    UNCLAIMED_PROBE_DIR,
    UNCLAIMED_PROBE,
    '# Notes\n\nNo lane reads this.\n',
    () => sh(process.execPath, [join('scripts', 'check-ledger.mjs'), '--format', 'json']),
  )
  const named = firedOn(r, 'ledger/unclaimed-document', '__nonvacuity_probe_unclaimed/notes.md')
  return {
    ok: r.code === 1 && named,
    detail: `a page under an unclaimed work/ folder → exit ${r.code}, ledger/unclaimed-document at its path: ${named}`,
  }
}

/**
 * The pair covers each other (plan 0481's sabotage row, kept as a gate row): `UNLANED` "fixed" with
 * a glob too wide, one that claims the probe's folder and a lane's folder too. The first rule goes
 * quiet on the probe, and the second reds the lane's pages, now claimed twice. It doubles the
 * proposals lane rather than every lane, so the JSON stays small: `check-ledger.mjs` exits right
 * after writing it, and a pipe on macOS dropped everything past 64 KiB when every page under
 * `work/` was claimed twice (measured). The rewrite edits a tracked file, restored by
 * `withRewrittenFile`.
 */
function gateLedgerClaimedTwice() {
  const lanes = join(repoRoot, 'scripts', 'lib', 'ledger-lanes.mjs')
  const widen = (text) =>
    text.replace(
      "  { name: 'work notes', glob: 'work/*.md' },\n",
      "  { name: 'work notes', glob: 'work/*.md' },\n" +
        "  { name: 'too wide', glob: 'work/{proposals,__nonvacuity_probe_unclaimed}/**' },\n",
    )
  const r = withRewrittenFile(lanes, widen, () =>
    withProbeDir(UNCLAIMED_PROBE_DIR, UNCLAIMED_PROBE, '# Notes\n\nNo lane reads this.\n', () =>
      sh(process.execPath, [join('scripts', 'check-ledger.mjs'), '--format', 'json']),
    ),
  )
  const unclaimedQuiet = !firedOn(r, 'ledger/unclaimed-document', '__nonvacuity_probe_unclaimed')
  const twice = firedOn(r, 'ledger/claimed-twice', 'work/proposals/')
  return {
    ok: r.code === 1 && unclaimedQuiet && twice,
    detail:
      `UNLANED widened over the probe and a lane → exit ${r.code}, unclaimed-document quiet on ` +
      `the probe: ${unclaimedQuiet}, claimed-twice on a proposal: ${twice}`,
  }
}

/**
 * The same, on `check:release`, and its two wrinkles are why this is not a
 * copy-paste of the row above.
 *
 * **It plants its own breaking changeset.** Several of this gate's rules
 * legitimately examine zero — a diff touching no package, a run with no declared
 * break — and declare it. The first attempt severed the breaking rule's
 * denominator and relied on the repo happening to carry a breaking changeset:
 * measured, 107 of the last 200 first-parent commits on `main` carry none, and
 * on those the fixture reported the MECHANISM dead when only the corpus had
 * moved. So the probe constructs the state it needs instead of borrowing it.
 *
 * `@nielspeter/eess-mermaid` is deliberate: nothing in the workspace depends on
 * it, so the planted break does not also trip `release/break-names-dependents`
 * and the probe stays about one rule.
 */
function gateReleaseDeadCheck() {
  const script = join(repoRoot, 'scripts', 'release-gate.mjs')
  const probe = join(repoRoot, '.changeset', '__nonvacuity_probe_break__.md')
  // Sever the RULE's own counter while its input stays non-empty — the pair the
  // merge's dead filter needs. The planted changeset below is what guarantees
  // the input half, so the member cannot declare its way out.
  const rewrite = (text) =>
    text.replace(
      /^ {6}examined: brokenOnPatchExamined,$/m,
      '      examined: 0, // non-vacuity probe: this rule stops evaluating',
    )
  const { json, terminal } = withProbe(
    probe,
    "---\n'@nielspeter/eess-mermaid': major\n---\n\n" +
      '**Breaking (@nielspeter/eess-mermaid):** non-vacuity probe — plan 0263.\n',
    () =>
      withRewrittenFile(script, rewrite, () => ({
        json: sh(process.execPath, [join('scripts', 'check-release.mjs'), '--format', 'json']),
        terminal: sh(process.execPath, [join('scripts', 'check-release.mjs')]),
      })),
  )
  const named = firedOn(json, 'emitter/pass-without-evidence')
  const terminalNamed = terminal.stderr.includes('emitter/pass-without-evidence')
  const othersHealthy = /[1-9]\d* pending/.test(terminal.stderr)
  return {
    ok: json.code === 1 && terminal.code === 1 && named && terminalNamed && othersHealthy,
    detail:
      `one dead rule among healthy ones \u2192 json exit ${json.code}, terminal exit ${terminal.code}, ` +
      `named emitter/pass-without-evidence: ${named && terminalNamed}, others still read: ${othersHealthy}`,
  }
}

/**
 * ADR-014's "a rule file exporting an evidence-free builder reds the CLI and
 * `checkAll`", on the CLI half — plan 0263 Phase 2.
 *
 * **Both doors had the same hole and neither was fixtured.** `runCheck` built its
 * report by pushing `attributeToRuleFile(builder.violations(), file)` into a bare
 * array, which drops everything but the violations; `checkAll` used `flatMap`.
 * Measured before the phase: this exact probe file ran to `"total": 0`,
 * `"examined": null`, exit 0. The plan's Phase 2 named only `checkAll`, so the
 * CLI half is a premise the phase did not check — which is bug 0267's subject.
 *
 * The probe is a rule file, not a source file, because that is the shape an
 * adopter writes: `export default [ … ]` is the documented returning form, and a
 * builder that hands back `[]` is what a hand-rolled one looks like.
 */
function gateBareBuilderRedsEveryCliDoor() {
  const bad = withProbe(
    PROBE_BARE_RULES,
    '// Non-vacuity probe (plan 0263 Phase 2): a builder with no receipt.\n' +
      'export default [{ violations: () => [] }]\n',
    () =>
      sh(EESS_TS, [
        'check',
        join('scripts', 'nonvacuity', '__nonvacuity_probe_bare.rules.ts'),
        '--format',
        'json',
      ]),
  )
  // By id, not by exit code: a rule file can exit 1 for a dozen reasons, and the
  // one this row answers for is the missing receipt.
  // By id AND by file: the finding must name the rule file it came from, which
  // is what the per-builder gate buys (bug 0026's seam). Asserting the id alone
  // passed while the finding carried `file: ''`.
  const named = firedOn(bad, 'emitter/no-receipt', '__nonvacuity_probe_bare.rules.ts')

  // **Every CLI door that reaches a verdict, not just `check`.** The first cut of
  // this fixture drove `check` alone, and reviews then measured `baseline` and
  // `--fix` passing the identical probe while the ADR row said "reds the CLI".
  // `baseline` was the worst: it wrote a baseline file — a persisted verdict —
  // from a builder that certified nothing; and once gated, deleting that gate
  // left the entire chain green because nothing asserted it. Three reviewers and
  // the author each measured that independently. A gate with no falsifier is the
  // defect this plan exists to remove, so every door is driven here, both ways.
  const rel = join('scripts', 'nonvacuity', '__nonvacuity_probe_bare.rules.ts')
  const drive = (source, args) => withProbe(PROBE_BARE_RULES, source, () => sh(EESS_TS, args))
  const runBaseline = (source) => {
    try {
      return drive(source, ['baseline', rel, '--output', PROBE_BASELINE_OUT])
    } finally {
      // In a `finally`, not after the call: a throw from `sh` used to skip the
      // cleanup and strand the artifact.
      rmSync(PROBE_BASELINE_OUT, { force: true })
    }
  }
  const badBaseline = runBaseline(BARE_BUILDER)
  const badFix = drive(BARE_BUILDER, ['check', rel, '--fix'])

  // **By id at every door, not by exit code at two of them.** This fixture's own
  // rule is three lines above — "a rule file can exit 1 for a dozen reasons" —
  // and the first cut then discriminated `baseline` and `--fix` with
  // `code === 1` alone. `--fix`'s exit code is the count of unfixable
  // violations and `baseline`'s is non-zero for ANY unsuppressable refusal, so
  // either would have been satisfied by a rule file that failed for an
  // unrelated reason. Both print the id and the rule file, so asserting them is
  // free. Found by four reviewers independently.
  const saysBare = (r) =>
    r.out.includes('emitter/no-receipt') && r.out.includes('__nonvacuity_probe_bare.rules.ts')
  const doorsRed =
    badBaseline.code === 1 && saysBare(badBaseline) && badFix.code === 1 && saysBare(badFix)

  // **The write path, which the dry run cannot answer for.** `--fix --apply`
  // used to compute repairs from the refused verdict and write them: measured,
  // a source file was rewritten while the same run printed `emitter/no-receipt`
  // and exited 1. The probe target must come back byte-identical.
  const FIX_TARGET_REL = join('scripts', 'nonvacuity', '__nonvacuity_probe_target.txt')
  const ORIGINAL = 'HELLOX rest of file\n'
  // A REAL `ArchFix` — `replacement` and `describe`, per `ArchFix` in
  // `packages/core/src/violation.ts`. The first cut wrote `text:` instead, so
  // `applyFixes` substituted the string "undefined" and printed
  // `fixed: undefined`. The byte-identity assertion still discriminated, but the
  // probe was not the shape it claimed to be, and the green control below asserts
  // on what was written.
  const fixLiteral =
    `fix: { file: ${JSON.stringify(FIX_TARGET_REL)}, start: 0, end: 6, ` +
    `replacement: "MUTATED", describe: "rewrite HELLOX" }`
  const violationLiteral =
    `{ rule: "x/fixable", message: "fixable", file: ${JSON.stringify(FIX_TARGET_REL)}, ` +
    `line: 1, ${fixLiteral} }`
  const bareFixable = `export default [{ violations: () => [${violationLiteral}] }]\n`
  const honestFixable =
    "import { collectResult } from '@nielspeter/eess'\n" +
    `export default [{ violations: () => collectResult([${violationLiteral}], ` +
    '{ examined: 9 }) }]\n'

  const withTarget = (source) => {
    try {
      writeFileSync(PROBE_FIX_TARGET, ORIGINAL)
      drive(source, ['check', rel, '--fix', '--apply'])
      return readFileSync(PROBE_FIX_TARGET, 'utf8')
    } finally {
      rmSync(PROBE_FIX_TARGET, { force: true })
    }
  }
  // Red: a refused verdict must leave the file byte-identical.
  const targetUntouched = withTarget(bareFixable) === ORIGINAL
  // **Green: `--fix --apply` must still fix things.** Without this the row is
  // satisfied by a `--fix` that refuses everything, or that applies nothing at
  // all — and the other green control (`cleanFix`) uses a builder with ZERO
  // violations, so it cannot tell those apart. An enforcement review measured
  // exactly that gap, and the over-refusal it was hiding.
  const targetFixed = withTarget(honestFixable) === 'MUTATED rest of file\n'
  // **And it must still fix when an UNRELATED rule reports a configuration
  // finding.** `bypassFilters` marks every one of those — a dead selector, a
  // stale exclusion — and they say the rule matched nothing, not that its verdict
  // is unreadable. A first cut refused the whole run on any of them, which made
  // `--fix --apply` a permanent no-op in any project with one mis-globbed preset
  // option. Nothing caught it: the other green controls use builders with no
  // findings at all, so neither could tell an over-refusal from a healthy run.
  //
  // Two separate falsifiers, because the first cut had two separate faults and
  // one control could not see both.
  //
  // (a) THE PREDICATE. The config finding rides on the SAME builder as the
  //     fixable violation, so only a predicate that refuses on `bypassFilters`
  //     rather than on the emitter's own ids drops that builder's fix.
  const configFindingLiteral =
    '{ rule: "probe/dead-glob", ruleId: "probe/dead-glob", element: "packages/zzz/**", ' +
    'message: "glob matched nothing", file: "", line: 0, bypassFilters: true }'
  const honestWithConfigFinding =
    "import { collectResult } from '@nielspeter/eess'\n" +
    `export default [{ violations: () => collectResult([${violationLiteral}, ` +
    `${configFindingLiteral}], { examined: 9 }) }]\n`
  const fixesDespiteConfigFinding = withTarget(honestWithConfigFinding) === 'MUTATED rest of file\n'

  // (b) THE SCOPE. A healthy builder beside a genuinely evidence-free one: the
  //     bare builder is refused, and the healthy builder's fix must still apply.
  //     A run-wide refusal — filtering the whole run's findings rather than each
  //     builder's — withholds it, which is the bundling ADR-014 §7 forbids at a
  //     door that can name its member.
  const honestBesideBare =
    "import { collectResult } from '@nielspeter/eess'\n" +
    `export default [{ violations: () => collectResult([${violationLiteral}], ` +
    '{ examined: 9 }) }, { violations: () => [] }]\n'
  const fixesBesideRefusedBuilder = withTarget(honestBesideBare) === 'MUTATED rest of file\n'

  // The green direction for each door. Without it, "reds on a bare builder" is
  // satisfied by a gate that reds on everything.
  const cleanCheck = drive(HONEST_BUILDER, ['check', rel, '--format', 'json'])
  const cleanBaseline = runBaseline(HONEST_BUILDER)
  const cleanFix = drive(HONEST_BUILDER, ['check', rel, '--fix'])
  const doorsGreen = cleanCheck.code === 0 && cleanBaseline.code === 0 && cleanFix.code === 0

  return {
    ok:
      bad.code === 1 &&
      named &&
      doorsRed &&
      doorsGreen &&
      targetUntouched &&
      targetFixed &&
      fixesDespiteConfigFinding &&
      fixesBesideRefusedBuilder,
    detail:
      `a bare builder \u2192 check ${bad.code} (named at its own file: ${named}), ` +
      `baseline ${badBaseline.code} (named: ${saysBare(badBaseline)}), ` +
      `--fix ${badFix.code} (named: ${saysBare(badFix)}); --apply wrote nothing: ` +
      `${targetUntouched}; an honest builder \u2192 ` +
      `${cleanCheck.code}/${cleanBaseline.code}/${cleanFix.code}, --apply still fixes: ` +
      `${targetFixed}, beside a config finding: ${fixesDespiteConfigFinding}, ` +
      `beside a refused builder: ${fixesBesideRefusedBuilder}`,
  }
}

/**
 * ADR-014's clause, in the OTHER dialect that publishes a binary — bug 0269.
 *
 * `eess-mermaid check` counted the throws from `builder.check()` and never
 * looked at what a rule examined, so `export default [{ check: () => {} }]`
 * printed `✓ eess-mermaid — 1 rule across 1 file · 0 failing` and exited 0.
 * ADR-014's row was written dialect-neutrally and read as though the family were
 * covered; measured, only `eess-ts` was.
 *
 * Three doors in one row, because they are one mechanism: the loader now keys on
 * the RECEIPT rather than on `check`, so a hand-rolled no-op is not a rule; a
 * rule file that contributes none reds instead of ticking over a zero
 * denominator; and a builder that hands back a bare array meets the kernel gate
 * and is named at its own rule file.
 */
function gateMermaidBareBuilder() {
  const rel = join('scripts', 'nonvacuity', '__nonvacuity_probe_mermaid.rules.ts')
  const drive = (source, args) =>
    withProbe(PROBE_MERMAID_RULES, source, () => sh(EESS_MERMAID, args))

  // By id AND by the file it names — the same standard the `eess-ts` row holds.
  const bare = drive('export default [{ violations: () => [] }]\n', [
    'check',
    rel,
    '--format',
    'json',
  ])
  const named = firedOn(bare, 'emitter/no-receipt', '__nonvacuity_probe_mermaid.rules.ts')
  // Exactly once: an earlier cut re-wrapped the gated findings with the raw
  // receipt's `examined`, which a bare array has none of, so the emitter's own
  // gate appended a second copy and the same finding printed twice.
  const once =
    (JSON.stringify(violationsOf(bare)).match(/emitter\/no-receipt/g) ?? []).length > 0 &&
    violationsOf(bare).filter((v) => v?.ruleId === 'emitter/no-receipt').length === 1

  // **By id, not by exit code**, for the same reason this file states three rows
  // above: a rule file can exit 1 for a dozen reasons. An earlier cut asserted
  // these two doors on the exit code alone, and an enforcement review measured
  // what that bought — the whole `cli/rule-file-contributed-no-rules` finding
  // could be deleted, message, remedy and id, with every gate still green.
  //
  // A hand-rolled object with only a `check` method is not a builder at all, and
  // is rejected LOUDLY by index rather than dropped.
  const noop = drive('export default [{ check: () => {} }]\n', ['check', rel, '--format', 'json'])
  const noopNamed =
    firedOn(noop, 'cli/rule-file-misconfigured', '__nonvacuity_probe_mermaid.rules.ts') &&
    JSON.stringify(violationsOf(noop)).includes('entry [0]')
  // A rule file that contributes nothing.
  const empty = drive('export default []\n', ['check', rel, '--format', 'json'])
  const emptyNamed = firedOn(
    empty,
    'cli/rule-file-contributed-no-rules',
    '__nonvacuity_probe_mermaid.rules.ts',
  )
  const bothRed = noop.code === 1 && noopNamed && empty.code === 1 && emptyNamed

  // The green direction, or "reds on a bare builder" is satisfied by a gate that
  // reds on everything.
  const clean = drive(
    "import { collectResult } from '@nielspeter/eess'\n" +
      'export default [{ violations: () => collectResult([], { examined: 7 }) }]\n',
    ['check', rel],
  )

  return {
    ok: bare.code === 1 && named && once && bothRed && clean.code === 0,
    detail:
      `a bare builder \u2192 ${bare.code} (named at its own file: ${named}, reported once: ${once}); ` +
      `a no-op builder \u2192 ${noop.code} (named by id and index: ${noopNamed}); ` +
      `a rule file with no rules \u2192 ${empty.code} (named by id: ${emptyNamed}); ` +
      `an honest builder \u2192 ${clean.code}`,
  }
}

function gateCorpusInertExclusion() {
  const { json, terminal } = withProbeDir(
    PROBE_CORPUS_INERT_EXCLUSION_DIR,
    PROBE_CORPUS_INERT_EXCLUSION,
    '# Non-vacuity probe\n\n' +
      '| Rule | Raw | Disposition |\n' +
      '| ---- | --- | ----------- |\n' +
      '| a | `src/__nonvacuity_does_not_exist__.ts:12` ' +
      '<!-- eess-exclude corpus/pointers-resolve: in a table cell, so it cannot reach --> | x |\n',
    () => ({
      json: corpusInProcess(['--format', 'json']),
      terminal: corpusInProcess([]),
    }),
  )
  const said = `${terminal.stdout}${terminal.stderr}`
  // Since ADR-028 the directive is a finding of its rule and no notice: its own sentence, at the
  // probe's file, in the terminal's output and among the JSON's findings. The pointer's finding
  // names the same file and rule, so neither of those alone says the directive was reported.
  const inert = (v) =>
    v.message.startsWith('This waiver waives nothing: ') &&
    v.file.endsWith('work/__nonvacuity_probe_inert_excl__/table.md')
  const warned =
    said.includes('This waiver waives nothing: ') && violationsOf(json).filter(inert).length === 1
  const stillFires = firedOn(
    json,
    'corpus/pointers-resolve',
    'work/__nonvacuity_probe_inert_excl__/table.md',
  )
  return {
    ok: terminal.code === 1 && warned && stillFires,
    detail: `inert in-cell directive → exit ${terminal.code}, directive reported: ${warned}, violation still fires: ${stillFires}`,
  }
}

function gateCorpusPointerAmbiguous() {
  const { json } = withProbe(
    PROBE_CORPUS_POINTER_AMBIGUOUS,
    '# Non-vacuity probe\n\nA bare filename two packages both have: `rule-builder.ts:1`\n',
    () => ({
      json: corpusInProcess(['--format', 'json']),
    }),
  )
  const file = 'docs/__nonvacuity_probe_pointer_ambiguous__.md'
  let saidAmbiguous = false
  let namedBoth = false
  try {
    const parsed = JSON.parse(json.stdout)
    const hit = parsed.violations.find(
      (v) => v.ruleId === 'corpus/pointers-resolve' && String(v.file).includes(file),
    )
    saidAmbiguous = hit !== undefined && hit.message.startsWith('ambiguous code pointer')
    namedBoth =
      hit !== undefined &&
      hit.message.includes('packages/core/src/rule-builder.ts') &&
      hit.message.includes('packages/ts/src/core/rule-builder.ts')
  } catch (err) {
    void err // unparseable output is a failure, reported by the flags below
  }
  return {
    ok: json.code === 1 && saidAmbiguous && namedBoth,
    detail: `bad → json exit ${json.code}, classed ambiguous: ${saidAmbiguous}, named both candidates: ${namedBoth}`,
  }
}

// Pointer resolution isn't region-split (unlike links), so one probe suffices.
function gateCorpusPointers() {
  return gateCorpusProbe(
    PROBE_CORPUS_POINTER,
    '# Non-vacuity probe\n\nA live claim about code that does not exist: `src/__nonvacuity_does_not_exist__.ts:12`\n',
    'corpus/pointers-resolve',
    'docs/__nonvacuity_probe_pointer__.md',
  )
}

/**
 * The widened corpus root (bug 0249) actually covers `work/` itself.
 *
 * Before that fix, seven documents — `work/README.md` among them — sat outside
 * every root, and the gate's summary was byte-identical with and without them.
 * A count nobody compares is not a check, so this plants a broken link where
 * only the widened root can see it.
 */
function gateCorpusWorkRoot() {
  return gateCorpusProbe(
    PROBE_CORPUS_WORK_ROOT,
    CORPUS_PROBE_LINK_MD,
    'corpus/broken-links',
    'work/__nonvacuity_probe_work_root__.md',
  )
}

/**
 * The widened root is LIVE, not merely present — the half a link probe cannot see.
 *
 * `gateCorpusWorkRoot` above plants a broken LINK in `work/`, which proves the
 * root reaches there. It does not prove the region's pointers are examined:
 * a frozen document's links are still gated, so appending `'work/**'` to the
 * frozen list leaves that probe green while live pointers drop from 463 to 18.
 * Measured on this tree, both directions. A pointer is the only element type
 * whose selector (`.areLive()`) reads the frozen flag, so this is the probe
 * that tells "in the corpus" from "actually examined".
 */
function gateCorpusWorkPointer() {
  // Bug 0561: the second pointer cites the line after the last of a two-line file that ends in a
  // newline, which a `split('\n').length` count let pass. The row asserts its stale finding and
  // the file's real line count, so the count regressing reds the row as surely as the root does.
  const twoLines = join(PROBE_CORPUS_WORK_POINTER_DIR, 'two-lines.ts')
  const { json } = withProbeDir(
    PROBE_CORPUS_WORK_POINTER_DIR,
    PROBE_CORPUS_WORK_POINTER,
    '# Non-vacuity probe\n\nA live claim about code that does not exist: `src/__nonvacuity_does_not_exist__.ts:12`\n\n' +
      'A line one past the end of a file: `work/__nonvacuity_probe_nested__/two-lines.ts:3`\n',
    () => {
      writeFileSync(twoLines, 'export const a = 1\nexport const b = 2\n')
      return {
        json: corpusInProcess(['--format', 'json']),
      }
    },
  )
  const file = 'work/__nonvacuity_probe_nested__/pointer.md'
  // Each planted pointer has its own clause: the missing file's, and the one past the end's.
  const missing = violationsOf(json).some(
    (v) =>
      v?.ruleId === 'corpus/pointers-resolve' &&
      String(v.file).includes(file) &&
      String(v.message).startsWith(
        'broken code pointer: "src/__nonvacuity_does_not_exist__.ts:12"',
      ),
  )
  const pastTheEnd = violationsOf(json).some(
    (v) =>
      v?.ruleId === 'corpus/pointers-resolve' &&
      String(v.file).includes(file) &&
      String(v.message).startsWith(
        'stale code pointer: work/__nonvacuity_probe_nested__/two-lines.ts has 2 lines;',
      ),
  )
  const ok =
    json.code === 1 && firedOn(json, 'corpus/pointers-resolve', file) && missing && pastTheEnd
  return {
    ok,
    detail: `bad → json exit ${json.code} (corpus/pointers-resolve, ${file}), missing file broken: ${missing}, one past the end stale with 2 lines: ${pastTheEnd}`,
  }
}

/**
 * The frozen-scope refusal is wired into the gate, not just into its unit test.
 *
 * `scripts/lib/frozen-scope.test.mjs` proves `nonTerminalFreezes` classifies
 * correctly. It cannot prove `check-corpus.mjs` calls it — delete the four-line
 * `if (overBroadFreezes.length > 0)` block and every one of those seven tests
 * stays green while the gate happily freezes `work/**`. That is bug 0127's
 * finding exactly, so this runs the real script body.
 *
 * The mutation is applied to a copy rather than to the tracked file: the other
 * script-level sabotages here restore in a `finally`, which a SIGKILL skips,
 * and the file this one would edit is the corpus gate itself. A copy that dies
 * unrestored is an untracked, `.gitignore`-matched, `check:integrity`-named
 * leftover; a half-restored `check-corpus.mjs` is a corrupted gate.
 *
 * Asserts the finding, not just the exit code: `check-corpus.mjs` exits 1 for any
 * violation at all, so a copy that reddened because the mutation broke something
 * unrelated would satisfy a bare exit check and prove nothing. So it runs as the
 * other start-up refusals' rows do (`gateCorpusStartUpRefusal`): `corpus/frozen-scope`
 * on the glob, on the parsed `--format json` report, which records the id for the
 * rule-id coverage audit (finding 6122), and the id before the refusal's text on
 * the terminal.
 */
function gateCorpusFrozenScope() {
  // Either layout prettier gives the list: one line, or one glob per line with a trailing comma.
  return gateCorpusStartUpRefusal(
    PROBE_CORPUS_FROZEN_SCRIPT,
    (source) => source.replace(/'work\/spikes\/\*\*',?(\s*)\]/, "'work/spikes/**', 'work/**',$1]"),
    'corpus/frozen-scope',
    'work/**',
    'check:corpus: work/** in `frozen` does not name a terminal folder',
  )
}

/**
 * A start-up refusal of `check:corpus` is a finding under its own rule id (bug 0675), wired into the
 * gate: a copy of the real script with one const changed (`mutate`), run from `scripts/` as the
 * frozen-scope row runs it, twice. With `--format json` it must exit 1 with the finding `ruleId` on
 * `element`, asserted on the parsed violation; on the terminal, exit 1 with the id before the text.
 */
function gateCorpusStartUpRefusal(probe, mutate, ruleId, element, text) {
  const original = readFileSync(join(repoRoot, 'scripts', 'check-corpus.mjs'), 'utf8')
  const mutated = mutate(original)
  if (mutated === original) {
    return {
      ok: false,
      detail: `${ruleId}: the gate no longer matches the sabotage pattern — the fixture would have run it against pristine config and called it covered`,
    }
  }
  const script = join('scripts', basename(probe))
  const { json, terminal } = withProbe(probe, mutated, () => ({
    json: sh(process.execPath, [script, '--format', 'json']),
    terminal: sh(process.execPath, [script]),
  }))
  const found = firedOn(json, ruleId, 'scripts/check-corpus.mjs', element)
  const named = terminal.stderr.includes(`${ruleId}: ${text}`)
  return {
    ok: json.code === 1 && found && terminal.code === 1 && named,
    detail: `--format json → exit ${json.code}, ${ruleId} on ${element}: ${found}; terminal → exit ${terminal.code}, the id before the refusal: ${named}`,
  }
}

function gateCorpusUnclassifiedRoot() {
  return gateCorpusStartUpRefusal(
    PROBE_CORPUS_UNCLASSIFIED_SCRIPT,
    (source) => source.replace(/const ROOTS = \[/, "const ROOTS = ['mystery/**', "),
    'corpus/unclassified-root',
    'mystery/',
    'check:corpus: mystery/ in ROOTS but not classified as site or repo-native',
  )
}

function gateCorpusSiteResolvesDirectories() {
  return gateCorpusStartUpRefusal(
    PROBE_CORPUS_SITE_OPTS_SCRIPT,
    (source) =>
      source.replace(/const SITE_OPTS = \{/, 'const SITE_OPTS = {\n    resolveDirectories: true,'),
    'corpus/site-resolves-directories',
    'SITE_OPTS.resolveDirectories',
    'check:corpus: SITE_OPTS.resolveDirectories is true',
  )
}

// Plan 0142 (closing bug 0141): an accepted proposal with no plan declaring
// it — planted directly in work/proposals/ so a fixture rebuilding the rule
// elsewhere can't stand in for proving the production script's own parser
// and correspondence are wired (bug 0127's lesson, applied on day one this
// time rather than found by review — see the bug's own Review section).
function gateCorpusProposalUncited() {
  return gateCorpusProbe(
    PROBE_CORPUS_PROPOSAL_UNCITED,
    '# Non-vacuity probe\n\n## Acceptance criteria\n\nBreak class: the probe itself.\n\n## Review — 2026-01-01\n\n**Ruling: Ship as-is**\n\n' +
      'Accepted, on purpose, with no implementing plan — the probe.\n',
    'corpus/accepted-proposal-uncited',
    'work/proposals/__nonvacuity_probe_proposal__.md',
  )
}

// Bug 0288. The ruling sits below a four-backtick example holding a lone triple-backtick run, with an
// ordinary fence after it. The hand-rolled fence regex read the inner run as a closer, paired the
// four-backtick closer with the later fence and blanked the ruling between them, so the proposal read
// as never reviewed and the gate agreed. By CommonMark the ruling is prose; this reds only if the
// script reads it that way.
function gateCorpusProposalRulingBehindFence() {
  return gateCorpusProbe(
    PROBE_CORPUS_PROPOSAL_FENCED,
    '# Non-vacuity probe\n\n## Acceptance criteria\n\nBreak class: the probe itself.\n\n## Review — 2026-01-01\n\n' +
      '````md\n```\n````\n\n**Ruling: Ship as-is**\n\n' +
      'Accepted, on purpose, with no implementing plan — the probe.\n\n```text\na later fence\n```\n',
    'corpus/accepted-proposal-uncited',
    'work/proposals/__nonvacuity_probe_proposal_fenced__.md',
  )
}

// Plan 0216: the board is a two-sided join, so it ships several rule ids. The
// harness's own comment at the plan-0142 probes warns that `gateCoverage()`
// asserts per-SCRIPT, not per-rule-id — a new rule inside an already-covered
// script is invisible to it. Enforcement and testing review both measured that
// exact hole here: the first version shipped three rule ids and one fixture,
// and both ADR-010 guards could be neutered to `if (false)` with the harness
// still reporting the gate green. One fixture per rule id below.
//
// The probe basenames are `__nonvacuity_probe_NNN-…__.md`, not `NNN-…md`: the
// `.gitignore` rule is `**/__nonvacuity_probe*`, a basename PREFIX, so a
// digit-led name escapes it (devops + testing review, measured under SIGKILL —
// the file survived and was `git add -A`-able inside a tracked corpus root).
// `PROPOSAL_NUMBER_RE` matches digits anywhere in the basename, so the number
// still parses; `__nonvacuity_probe_9001-matched__.md` set this precedent.

/** Splice a row into the `## Board` table — structurally, not by row numbering. */
function spliceBoardRow(text, row) {
  const lines = text.split('\n')
  const head = lines.findIndex((l) => /^##\s+Board\s*$/.test(l))
  if (head < 0) return text // no board section → no-op → the guard throws
  let last = -1
  for (let i = head; i < lines.length; i += 1) {
    if (/^\|/.test(lines[i])) last = i
    else if (last >= 0 && lines[i].trim() === '') break
  }
  if (last < 0) return text
  lines.splice(last + 1, 0, row)
  return lines.join('\n')
}

const BOARD_MD = join(repoRoot, 'work', 'proposals', 'PROPOSALS.md')
const BOARD_REL = 'work/proposals/PROPOSALS.md'

/** Rewrite the real board, run the production script (json), assert one rule. */
function gateBoardRewrite(ruleId, rewrite, elementFragment, fileFragment = BOARD_REL) {
  const { json } = withRewrittenFile(BOARD_MD, rewrite, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok = json.code === 1 && firedOn(json, ruleId, fileFragment, elementFragment)
  return { ok, detail: `bad → json exit ${json.code} (${ruleId})` }
}

/** Plant a proposal file, run the production script (json), assert one rule. */
function gateProposalProbe(probePath, contents, ruleId, elementFragment) {
  const { json } = withProbe(probePath, contents, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok = json.code === 1 && firedOn(json, ruleId, undefined, elementFragment)
  return { ok, detail: `bad → json exit ${json.code} (${ruleId})` }
}

// --- board: the drift the rule exists for -----------------------------------
// The probe plants a proposal AND a board row rather than mutating a real row,
// so it hard-codes no live verdict. `Rewrite needed` on purpose: an accepted
// ruling would also trip `corpus/accepted-proposal-uncited`.
function gateCorpusProposalBoardRuling() {
  const row =
    '| [998 — non-vacuity probe](./__nonvacuity_probe_998-board__.md) | Low | 🔵 Reviewed | ' +
    'Reject | self-found | — |'
  const { json } = withProbe(
    PROBE_CORPUS_BOARD_PROPOSAL,
    '# Proposal 998 — non-vacuity probe\n\n**State:** Draft — probe.\n\n' +
      '## Review — 2026-01-01\n\n**Ruling: Rewrite needed**\n\n' +
      'The board row planted beside this says `Reject`. The disagreement is the probe.\n',
    () =>
      withRewrittenFile(
        BOARD_MD,
        (t) => spliceBoardRow(t, row),
        () => ({
          json: corpusInProcess(['--format', 'json']),
        }),
      ),
  )
  const ok =
    json.code === 1 &&
    firedOn(json, 'corpus/proposal-board-ruling-drift', 'work/proposals/PROPOSALS.md', '998')
  return {
    ok,
    detail: `bad → json exit ${json.code} (corpus/proposal-board-ruling-drift)`,
  }
}

// --- board: the three ADR-010 guards, which shipped uncovered ---------------
// The outermost one — the board document itself absent — is the case product and
// enforcement review both measured printing an affirmative "board agrees with
// each file" over zero rows.
function gateCorpusBoardMissing() {
  const { json } = withRemovedFile(BOARD_MD, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok = json.code === 1 && firedOn(json, 'corpus/proposal-board-missing')
  return {
    ok,
    detail: `bad → json exit ${json.code} (corpus/proposal-board-missing)`,
  }
}

function gateCorpusBoardUnreadable() {
  return gateBoardRewrite('corpus/proposal-board-unreadable', (t) =>
    t.replace(/^(\|\s*Item\s*\|[^\n]*?\|\s*)Ruling(\s*\|)/m, '$1Verdict$2'),
  )
}

function gateCorpusBoardExaminedNothing() {
  // Every Item cell loses its leading number, so every row is unkeyable. The
  // per-row finding fires too; this asserts the DENOMINATOR guard specifically.
  return gateBoardRewrite('corpus/proposal-board-examined-nothing', (t) =>
    t.replace(/^\| \[(\d{3}) /gm, '| [P$1 '),
  )
}

// --- board: the three holes the one-sided first version let through ----------
function gateCorpusProposalMissingFromBoard() {
  return gateBoardRewrite(
    'corpus/proposal-missing-from-board',
    (t) =>
      t
        .split('\n')
        .filter((l) => !/^\| \[006 /.test(l))
        .join('\n'),
    '006',
    // This finding is attributed to the proposal that fell off the board, not to
    // the board — that is the file whose author has to act.
    'work/proposals/006-mermaid-beyond-classdiagram.md',
  )
}

// The ghost's number is far from the live sequence on purpose: it was 042, and
// the row stopped firing the day a real proposal 042 was filed.
function gateCorpusBoardRowUnresolved() {
  return gateBoardRewrite(
    'corpus/proposal-board-row-unresolved',
    (t) =>
      spliceBoardRow(
        t,
        '| [996 — ghost](./__nonvacuity_probe_996-ghost__.md) | Low | 🔵 Reviewed | Reject | self-found | — |',
      ),
    '996',
  )
}

function gateCorpusProposalNumberDuplicated() {
  // A second file claiming 003 — what a botched `git mv` into promoted/ makes.
  return gateProposalProbe(
    PROBE_CORPUS_PROPOSAL_DUP,
    '# Proposal 003 — duplicate-number probe\n\n**State:** Draft — probe.\n',
    'corpus/proposal-number-duplicated',
    '003',
  )
}

// The accepted-proposal -> plan rule is live-only, so its denominator drains as
// proposals promote or freeze. Devops review found it had never carried the
// zero-guard the board rule gained, and the guard then shipped without a fixture
// of its own — the same omission one level down. Sabotage: demote every live
// accepted proposal, so nothing is accepted while reviews plainly happened.
//
// Bug 0597: this once demoted one named proposal, which was the lane's only
// accepted one when it was written, so recording a second accepted ruling left
// the violating input unviolated. The accepted set is now read the way the gate
// reads it (`isAccepted(operativeRuling(text))`), and the row requires both that
// it demoted at least one proposal and that none is left accepted.
const PROPOSALS_DIR = join(repoRoot, 'work', 'proposals')

// Loaded when the row runs, never at the top: the merge job runs this script with Node builtins only
// (no `npm ci`), and these modules reach a workspace package. A shard job has installed and built.
const rulingReader = () => createRequire(import.meta.url)('./lib/proposal-ruling.mjs')
// `require` resolves with its own export conditions, and eess-md exports `./internal` for `import`
// only, so the path is resolved the way an import resolves it, then loaded.
const proseReader = () =>
  createRequire(import.meta.url)(fileURLToPath(import.meta.resolve('@nielspeter/eess-md/internal')))

function proposalFiles(dir) {
  const out = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) out.push(...proposalFiles(path))
    else if (entry.name.endsWith('.md') && entry.name !== 'PROPOSALS.md') out.push(path)
  }
  return out
}

const acceptedProposalFiles = () => {
  const { isAccepted, operativeRuling } = rulingReader()
  return proposalFiles(PROPOSALS_DIR).filter((p) =>
    isAccepted(operativeRuling(readFileSync(p, 'utf8'))),
  )
}

/**
 * Rewrite the operative Ruling line, and only it, to a ruling that is not accepted. The operative
 * line is the last `**Ruling: …**` line outside fenced code. It is found in `proseText`'s reading,
 * the one fence reader, which keeps every line in place, so its index is the raw line's.
 * `operativeRulingLine` is not used: it names the blank line above a ruling (bug 0326). The row
 * then re-reads every file with the gate's reader, so a line this misses fails it closed.
 */
function demoteOperativeRuling(text) {
  const { operativeRuling } = rulingReader()
  const { proseText } = proseReader()
  const written = `**Ruling: ${operativeRuling(text)}**`
  const prose = proseText(text, 'closed-fences').split('\n')
  const at = prose.findLastIndex((line) => line.includes(written))
  const lines = text.split('\n')
  if (at === -1 || !(lines[at] ?? '').includes(written)) {
    throw new Error(
      `non-vacuity: no ${written} line outside fenced code, so this probe cannot demote it. ` +
        'The ruling reader and the file disagree.',
    )
  }
  lines[at] = (lines[at] ?? '').replace(written, '**Ruling: Docs-only**')
  return lines.join('\n')
}

/** Rewrite each file in turn, restoring every one on any exit (nested `withRewrittenFile`). */
function withRewrittenFiles(paths, rewrite, fn) {
  const [first, ...rest] = paths
  if (first === undefined) return fn()
  return withRewrittenFile(first, rewrite, () => withRewrittenFiles(rest, rewrite, fn))
}

function gateCorpusAcceptedDenominatorEmpty() {
  const accepted = acceptedProposalFiles()
  if (accepted.length === 0) {
    return {
      ok: false,
      detail:
        'no live proposal is accepted, so this probe cannot build its input. If any ruling parses, ' +
        'the gate already reports corpus/accepted-proposal-denominator-empty on the real corpus; ' +
        'if none does, the ruling reader is what to check',
    }
  }
  const { json, remaining } = withRewrittenFiles(accepted, demoteOperativeRuling, () => ({
    remaining: acceptedProposalFiles().length,
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok =
    remaining === 0 &&
    json.code === 1 &&
    firedOn(json, 'corpus/accepted-proposal-denominator-empty')
  return {
    ok,
    detail:
      `demoted ${String(accepted.length)} accepted proposal(s), ${String(remaining)} left accepted; ` +
      `bad → json exit ${json.code} (corpus/accepted-proposal-denominator-empty)`,
  }
}

// --- plan 0218: proposal content -------------------------------------------
//

function corpusSabotage(path, rewrite, ruleId, elementFragment) {
  const json = withRewrittenFile(path, rewrite, () => corpusInProcess(['--format', 'json']))
  const ok = json.code === 1 && firedOn(json, ruleId, undefined, elementFragment)
  return { ok, detail: `bad → json exit ${json.code} (${ruleId})` }
}

const P006 = join(repoRoot, 'work', 'proposals', '006-mermaid-beyond-classdiagram.md')

// 006 is the one live proposal this rule examines, and the one that owed the
// section — so removing it again is the exact violating input.
function gateCorpusProposalCriteria() {
  return corpusSabotage(
    P006,
    (t) => t.replace('\n## Acceptance criteria\n', '\n## Criteria, renamed away\n'),
    'corpus/proposal-states-no-acceptance-criteria',
    '006',
  )
}

// Plan 0496: the rule reads the section at depth 2, through `haveSection`'s `depth`. Demoting 006's
// section one level keeps its name and loses it, which a name-only rule would pass.
function gateCorpusProposalCriteriaDepth() {
  return corpusSabotage(
    P006,
    (t) => t.replace('\n## Acceptance criteria\n', '\n### Acceptance criteria\n'),
    'corpus/proposal-states-no-acceptance-criteria',
    '006',
  )
}

// PR #252: the section must hold something. Emptying 006's section, keeping its heading, reds the
// content rule while the heading rule stays green.
function gateCorpusProposalCriteriaEmpty() {
  return corpusSabotage(
    P006,
    (t) =>
      t.replace(
        /\n## Acceptance criteria\n[\s\S]*?\n(## Review)/,
        '\n## Acceptance criteria\n\n$1',
      ),
    'corpus/proposal-acceptance-criteria-empty',
    '006',
  )
}

// Proposal 004 is ruled `Docs-only` and owned by bug 0219. Strip the bug's
// declaration and the remedy has no owner — which is the state 004 was actually
// in for ten days. The declaration is matched written plain or as a link: plan
// 0542 linked it, and a probe pinned to one spelling stops proving anything.
function gateCorpusDocsOnlyOwner() {
  return corpusSabotage(
    join(repoRoot, 'work', 'bugs', 'fixed', '0219-corpus-listing-surface-is-undocumented.md'),
    (t) => t.replace(/- \*\*Implements:\*\* (?:proposal 004|\[proposal 004\]\([^)]*\))\n/, ''),
    'corpus/docs-only-ruling-names-no-owner',
    '004',
  )
}

// --- the `Promoted` obligation ----------------------------------------------
// Three rules the plan's first version argued were not owed. Review falsified
// that: a `Promoted` proposal naming nothing passed both gates green.
const PROMOTED_PROBE_HEAD = '# Proposal 997 — non-vacuity probe\n\n'

function gateCorpusPromotedNamesNoOwner() {
  return gateProposalProbe(
    PROBE_CORPUS_PROMOTED,
    `${PROMOTED_PROBE_HEAD}**State:** Promoted — naming no successor at all.\n\n` +
      '## Review — 2026-01-01\n\n**Ruling: Ship as-is**\n',
    'corpus/promoted-proposal-names-no-owner',
    '997',
  )
}

function gateCorpusPromotedNotDispatchable() {
  return gateProposalProbe(
    PROBE_CORPUS_PROMOTED,
    `${PROMOTED_PROBE_HEAD}**State:** Promoted — on a ruling that is live work.\n\n` +
      '## Review — 2026-01-01\n\n**Ruling: Rewrite needed**\n',
    'corpus/promoted-proposal-not-dispatchable',
    '997',
  )
}

function gateCorpusPromotedHasHeldAsks() {
  return gateProposalProbe(
    PROBE_CORPUS_PROMOTED,
    `${PROMOTED_PROBE_HEAD}**State:** Promoted — with an ask still Held.\n\n` +
      '## Review — 2026-01-01\n\n**Ruling: Ship as-is**\n\n' +
      '| ask | disposition | owner |\n| --- | --- | --- |\n' +
      '| **A1** — the probe | **Held** | not rejected, not ready |\n',
    'corpus/promoted-proposal-has-held-asks',
    '997',
  )
}

// A Review section whose Ruling doesn't parse to the closed vocabulary must
// be its own finding, not silently "not accepted" — the exact failure mode
// bug 0141's own first draft committed against its own reproduction (a
// four-reviewer-independent find, 2026-08-14).
function gateCorpusRulingUnparseable() {
  return gateCorpusProbe(
    PROBE_CORPUS_RULING_UNPARSEABLE,
    '# Non-vacuity probe\n\n## Acceptance criteria\n\nBreak class: the probe itself.\n\n## Review — 2026-01-01\n\n' +
      '**Ruling: ship as-is — old-style free prose, garbled on purpose.**\n\nThe probe.\n',
    'corpus/proposal-ruling-unparseable',
    'work/proposals/__nonvacuity_probe_ruling__.md',
  )
}

// Branch review (testing + enforcement, independently, both by mutation):
// the two probes above are both unmatched-left probes. Neutering
// declaredImplements() to always return null, or loosening IMPLEMENTS_RE to
// a prose-matching pattern that reproduces the exact 0089/0101 false-
// positive shape bug 0141 exists to prevent, left every fixture above still
// green — nothing ever asserted that a REAL match makes the check pass, or
// that a prose-only mention (this repo's only real citation shape today)
// still fails it. This closes both directions with one probe pair: plant an
// accepted proposal, first cite it only in prose (must stay red), then swap
// to a real **Implements:** line (must go green), asserted both ways in one
// run so a regression in either direction fails this row.
function gateCorpusProposalImplementsDiscriminates() {
  const proposalMd =
    '# Non-vacuity probe\n\n## Acceptance criteria\n\nBreak class: the probe itself.\n\n## Review — 2026-01-01\n\n**Ruling: Ship as-is**\n\n' +
    'Accepted — the discrimination probe.\n'
  // Deliberately contains the word "implements" near "proposal 9001", in a
  // negating sentence — a loose prose-matching regex (testing review's
  // mutation: /[Ii]mplements[^\n]*?proposal\s+(\d+)/) reads this as a match
  // despite the negation; a probe that merely avoids the word "implements"
  // wouldn't exercise that specific, demonstrated vulnerability.
  const proseOnlyPlanMd =
    '# Non-vacuity probe plan\n\n## Status\n\n' +
    'This plan implements nothing from proposal 9001; it is explicitly out of scope.\n'
  const declaredPlanMd =
    '# Non-vacuity probe plan\n\n## Status\n\n- **Implements:** proposal 9001\n'
  // Bug 0232. This used to compare GLOBAL exit codes — `declared → code === 0`
  // — which is a claim about the whole corpus, not about the probe. Any
  // unrelated stale pointer anywhere made it false, and the harness then
  // reported THIS gate as vacuous while the gate was working perfectly. Six
  // sibling fixtures in this file already keep the clean-baseline arm out of
  // the verdict for exactly that reason ("exit 1 alone is weak here — in-flight
  // violations exist"); this one did not. Both directions are now assertions
  // about the probe's own finding, so a dirty baseline is irrelevant.
  const UNCITED = 'corpus/accepted-proposal-uncited'
  const PROBE_FILE = '__nonvacuity_probe_9001-matched__'
  try {
    writeFileSync(PROBE_CORPUS_PROPOSAL_MATCHED, proposalMd)
    writeFileSync(PROBE_CORPUS_PLAN_IMPLEMENTS, proseOnlyPlanMd)
    const prose = corpusInProcess(['--format', 'json'])
    const proseFired = prose.code === 1 && firedOn(prose, UNCITED, PROBE_FILE, '9001')

    writeFileSync(PROBE_CORPUS_PLAN_IMPLEMENTS, declaredPlanMd)
    const declared = corpusInProcess(['--format', 'json'])
    const declaredSilent = !firedOn(declared, UNCITED, PROBE_FILE, '9001')

    // `!firedOn(...)` ALONE would be fail-open: `violationsOf` returns [] for
    // output it cannot parse, so a crashed run reads as "the finding is
    // absent". Requiring the declared run to carry exactly one violation FEWER
    // than the prose run closes that — a crash gives 0, not n-1 — and it says
    // the stronger thing besides: the ONLY difference the declaration made was
    // this finding. Both runs share whatever else the corpus is carrying, so
    // the subtraction holds on a dirty baseline as well as a clean one.
    const before = violationsOf(prose).length
    const after = violationsOf(declared).length
    const onlyThisChanged = before > 0 && after === before - 1

    const ok = proseFired && declaredSilent && onlyThisChanged
    return {
      ok,
      detail:
        `discriminates cited-in-prose from declared · prose-only ${UNCITED} on the probe: ` +
        `${proseFired ? 'fired' : 'DID NOT FIRE'} · declared: ${declaredSilent ? 'silent' : 'STILL FIRED'} ` +
        `· violations ${String(before)} → ${String(after)} (want one fewer) · ` +
        `declared exit ${declared.code} (informational — a dirty corpus is not this gate's business)`,
    }
  } finally {
    rmSync(PROBE_CORPUS_PROPOSAL_MATCHED, { force: true })
    rmSync(PROBE_CORPUS_PLAN_IMPLEMENTS, { force: true })
  }
}

// A plan with an "**Implements:**"-shaped line that doesn't parse (garbled
// number, wrong keyword) is its own finding — mirrors the Ruling side's
// probe above, closing the coverage gap the second review round found.
function gateCorpusPlanImplementsUnparseable() {
  return gateCorpusProbe(
    PROBE_CORPUS_PLAN_IMPLEMENTS_UNPARSEABLE,
    '# Non-vacuity probe plan\n\n## Status\n\n- **Implements:** prop 004\n',
    'corpus/plan-implements-unparseable',
    'work/plans/__nonvacuity_probe_implements_unparseable__.md',
  )
}

// A plan declaring "**Implements:** proposal N" where no proposal N exists —
// the dangling-target check found uncovered in the same review round.
function gateCorpusPlanImplementsUnresolved() {
  return gateCorpusProbe(
    PROBE_CORPUS_PLAN_IMPLEMENTS_UNRESOLVED,
    '# Non-vacuity probe plan\n\n## Status\n\n- **Implements:** proposal 88888\n',
    'corpus/plan-implements-unresolved',
    'work/plans/__nonvacuity_probe_implements_unresolved__.md',
  )
}

// --- Gate: check:mermaid-parses (plan 0427) — production script ---
// The real gate over the real tree for the parse rule; a scratch git repository for its two
// guards, because the gate's population is what git tracks and this tree has no stale exclusion
// and no shortage of blocks to plant one into without editing the gate itself.
const MERMAID_PARSES = join(repoRoot, 'scripts', 'check-mermaid-parses.mjs')
const MANIFESTO = join(repoRoot, 'docs', 'manifesto.md')
const MANIFESTO_EDGE = /^( {4}Service --> Repository)$/m

function gateMermaidParsesManifestoBreak() {
  let brokenLine = 0
  const rewrite = (text) => {
    const next = text.replace(MANIFESTO_EDGE, '$1\n    Route -->')
    brokenLine = next.split('\n').indexOf('    Route -->') + 1
    return next
  }
  const { json, terminal } = withRewrittenFile(MANIFESTO, rewrite, () => ({
    json: sh(process.execPath, [MERMAID_PARSES, '--format', 'json']),
    terminal: sh(process.execPath, [MERMAID_PARSES]),
  }))
  ASSERTED_RULE_IDS.add('eess/mermaid-blocks-parse')
  const onLine = violationsOf(json).some(
    (v) =>
      v?.ruleId === 'eess/mermaid-blocks-parse' &&
      String(v?.file ?? '').endsWith('docs/manifesto.md') &&
      v?.line === brokenLine &&
      String(v?.message ?? '').includes('does not parse with mermaid'),
  )
  return {
    ok: json.code === 1 && terminal.code === 1 && brokenLine > 0 && onLine,
    detail:
      `a dangling Route --> on docs/manifesto.md:${brokenLine} → json exit ${json.code}, ` +
      `terminal exit ${terminal.code}, finding on that line: ${onLine}`,
  }
}

/** Run the gate from a scratch git repository holding `files` (path → Markdown). */
function runMermaidParsesIn(files, args = [], untracked = {}, deleted = []) {
  const dir = mkdtempSync(join(tmpdir(), 'eess-nonvacuity-mermaid-parses-'))
  try {
    for (const [rel, text] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, rel)), { recursive: true })
      writeFileSync(join(dir, rel), text)
    }
    spawnSync('git', ['init', '-q'], { cwd: dir })
    spawnSync('git', ['add', '-A'], { cwd: dir })
    for (const [rel, text] of Object.entries(untracked)) writeFileSync(join(dir, rel), text)
    for (const rel of deleted) rmSync(join(dir, rel))
    const r = spawnSync(process.execPath, [MERMAID_PARSES, ...args], { cwd: dir, encoding: 'utf8' })
    return {
      code: r.status ?? 2,
      out: `${r.stdout ?? ''}${r.stderr ?? ''}`,
      stdout: r.stdout ?? '',
    }
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}

const VALID_MERMAID = '# a\n\n```mermaid\ngraph TD\n  A --> B\n```\n'
const BROKEN_MERMAID = '# a\n\n```mermaid\ngraph TD\n  Route -->\n```\n'
const EXCLUDED_TREES = [
  'scripts/nonvacuity',
  'packages/md/tests/fixtures',
  'packages/crossvalidate/tests/fixtures',
]
/** One file under each exclusion, holding `text`. */
const underEachExclusion = (text) =>
  Object.fromEntries(EXCLUDED_TREES.map((tree) => [`${tree}/x.md`, text]))

// Every exclusion holds only VALID blocks: each suppresses nothing, so each must be named. A
// guard that counted blocks or documents instead of violations would pass this repository.
function gateMermaidParsesStaleExclusion() {
  const files = { 'a.md': VALID_MERMAID, ...underEachExclusion(VALID_MERMAID) }
  const r = runMermaidParsesIn(files)
  const named = EXCLUDED_TREES.filter((tree) =>
    r.out.includes(`the exclusion '${tree}/**' suppresses no failing Mermaid block`),
  )
  // The machine stream carries the same findings, or an agent reading it sees a red exit and
  // nothing that explains it.
  const json = runMermaidParsesIn(files, ['--format', 'json'])
  ASSERTED_RULE_IDS.add('eess/mermaid-exclusion-stale')
  const inStream = violationsOf(json).filter(
    (v) => v?.ruleId === 'eess/mermaid-exclusion-stale',
  ).length
  return {
    ok: r.code === 1 && named.length === 3 && json.code === 1 && inStream === 3,
    detail:
      `exclusions holding only valid blocks → exit ${r.code}, ${named.length} of 3 named stale; ` +
      `json exit ${json.code}, ${inStream} of 3 in the stream`,
  }
}

// Every block is excluded: the run examined nothing and must not read as a pass.
function gateMermaidParsesNoBlock() {
  const r = runMermaidParsesIn(underEachExclusion(BROKEN_MERMAID))
  const refused = r.out.includes('loaded zero units') && r.out.includes('0 mermaid blocks parsed')
  return {
    ok: r.code === 1 && refused && !r.out.includes('suppresses no failing'),
    detail: `a repository whose every block is excluded → exit ${r.code}, refused as empty: ${refused}`,
  }
}

// A broken block in a dot directory reds: `**` alone skips `.claude/` and `.changeset/`, so a
// gate selecting by glob instead of by what git sees would pass this repository green.
function gateMermaidParsesDotDirectory() {
  const r = runMermaidParsesIn({
    ...underEachExclusion(BROKEN_MERMAID),
    '.claude/skills/x/SKILL.md': BROKEN_MERMAID,
  })
  const named = r.out.includes('.claude/skills/x/SKILL.md:5')
  return {
    ok: r.code === 1 && named && !r.out.includes('suppresses no failing'),
    detail: `a broken block under .claude/ → exit ${r.code}, named on its line: ${named}`,
  }
}

// A new file not yet added is checked: an author runs the gate before `git add`, and a gate
// reading only the index would pass the diagram they just wrote.
function gateMermaidParsesUntracked() {
  const r = runMermaidParsesIn(underEachExclusion(BROKEN_MERMAID), [], { 'new.md': BROKEN_MERMAID })
  const named = r.out.includes('new.md:5')
  return {
    ok: r.code === 1 && named,
    detail: `a broken block in a file not yet added → exit ${r.code}, named on its line: ${named}`,
  }
}

// A tracked file deleted but not staged is skipped, not misread (bug 0442): `--cached` still lists
// it, and the gate used to report it as a file eess-md failed to load. A broken block beside it must
// still be named, so a gate that skipped everything would not pass this row.
function gateMermaidParsesDeletedFile() {
  const r = runMermaidParsesIn({ 'a.md': BROKEN_MERMAID, 'gone.md': VALID_MERMAID }, [], {}, [
    'gone.md',
  ])
  const named = r.out.includes('a.md:5')
  const misread = r.out.includes('gone.md')
  return {
    ok: r.code === 1 && named && !misread,
    detail: `a broken block beside a deleted, unstaged file → exit ${r.code}, named on its line: ${named}, deleted file mentioned: ${misread}`,
  }
}

// A path the root glob would read as a pattern is refused, not checked as something else.
function gateMermaidParsesUnsafePath() {
  const r = runMermaidParsesIn({
    ...underEachExclusion(BROKEN_MERMAID),
    'a[1].md': VALID_MERMAID,
  })
  const refused = r.out.includes('a[1].md contains a glob character')
  return {
    ok: r.code === 1 && refused,
    detail: `a tracked a[1].md → exit ${r.code}, refused: ${refused}`,
  }
}

// --- Gate: corpus/adr-extends (plan 0406) — production tier (bug 0127) ---
// The real `scripts/check-corpus.mjs` runs `beLinkedBack()` over the ADRs'
// `**Extends:**` relation. Two sabotages of real ADRs, no probe file planted, so
// no gate needs an exclusion.
const ADR_010 = join(repoRoot, 'adr', '010-a-pass-is-constructed-from-evidence.md')
const ADR_014 = join(repoRoot, 'adr', '014-the-emitter-refuses-a-verdict-without-evidence.md')
const ADR_016 = join(
  repoRoot,
  'adr',
  '016-a-bounded-instrument-limits-knowledge-never-the-verdict.md',
)
const LINK_TO_014 =
  /\[[^\]]*\]\([^)]*014-the-emitter-refuses-a-verdict-without-evidence\.md[^)]*\)/g
const EXTENDS_LINE = /^(- )?\*\*Extends:\*\*.*\n\n?/m

// One-way: ADR-010 no longer links to ADR-014, so ADR-014's declaration is
// unanswered. The rewrite must leave no link to ADR-014 at all, or a later
// incidental link would let this row blame the rule for a link it did not remove.
// The finding must sit on ADR-014 and name ADR-010 — not the zero-examined one.
function gateCorpusExtendsOneWay() {
  const rewrite = (text) => {
    const next = text.replace(LINK_TO_014, 'ADR-014')
    if (LINK_TO_014.test(next)) {
      throw new Error('non-vacuity: a link from ADR-010 to ADR-014 survived the rewrite')
    }
    return next
  }
  const { json } = withRewrittenFile(ADR_010, rewrite, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok =
    json.code === 1 &&
    firedNamingPayload(
      json,
      'corpus/adr-extends-linked-back',
      'adr/014-the-emitter-refuses-a-verdict-without-evidence.md',
      'adr/010-a-pass-is-constructed-from-evidence.md does not link back',
    )
  return {
    ok,
    detail: `ADR-010 stops linking ADR-014 → json exit ${json.code}`,
  }
}

// One-way through a list item: ADR-009 no longer links to ADR-016, so ADR-016's
// `- **Extends:**` list item is unanswered for ADR-009. ADR-016 is the one ADR
// whose declaration is a list item, so this is the production row for that shape;
// without it, a selector that stopped reading list items would leave ADR-014's
// paragraph keeping the count above zero and the two rows above green.
const ADR_009 = join(repoRoot, 'adr', '009-agent-first-failure-surfaces.md')
const LINK_TO_016 =
  /\[[^\]]*\]\([^)]*016-a-bounded-instrument-limits-knowledge-never-the-verdict\.md[^)]*\)/g
function gateCorpusExtendsListItem() {
  const rewrite = (text) => {
    const next = text.replace(LINK_TO_016, 'ADR-016')
    if (LINK_TO_016.test(next)) {
      throw new Error('non-vacuity: a link from ADR-009 to ADR-016 survived the rewrite')
    }
    return next
  }
  const { json } = withRewrittenFile(ADR_009, rewrite, () => ({
    json: corpusInProcess(['--format', 'json']),
  }))
  const ok =
    json.code === 1 &&
    firedNamingPayload(
      json,
      'corpus/adr-extends-linked-back',
      'adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md',
      'adr/009-agent-first-failure-surfaces.md does not link back',
    )
  return {
    ok,
    detail: `ADR-009 stops linking ADR-016 → json exit ${json.code}`,
  }
}

// Every label removed: ADR-014 and ADR-016 lose their `**Extends:**` lines, so the
// rule selects nothing. It must fail with the zero-examined finding under its own
// id — the row that catches the production rule being given `.expectEmpty()`.
function gateCorpusExtendsEveryLabelRemoved() {
  const drop = (text) => text.replace(EXTENDS_LINE, '')
  // Every ADR that declares one, found rather than listed: a third declaration (ADR-021) left a label
  // standing when this named only ADR-014 and ADR-016, and the row went green.
  const declaring = readdirSync(join(repoRoot, 'adr'))
    .filter((f) => f.endsWith('.md'))
    .map((f) => join(repoRoot, 'adr', f))
    .filter((f) => EXTENDS_LINE.test(readFileSync(f, 'utf8')))
  const run = (files) =>
    files.length === 0
      ? { json: corpusInProcess(['--format', 'json']) }
      : withRewrittenFile(files[0], drop, () => run(files.slice(1)))
  const { json } = run(declaring)
  const ok =
    json.code === 1 &&
    firedNamingPayload(json, 'corpus/adr-extends-linked-back', '', 'examined zero units')
  return {
    ok: ok && declaring.length >= 2,
    detail: `no Extends label left in ${declaring.length} ADR(s) → json exit ${json.code}`,
  }
}

// --- Node-script gates (crossval / adr / links / review-harness): exit 1 = expected violation ---
/**
 * Plan 0413's sabotage rows: [row, file under packages/mermaid/dist, from, to, scenario]. One row per
 * behaviour the line map mirrors that its canary can see. "Frontmatter's trailing blanks", on the
 * plan's list, is not one: Mermaid's final `trimStart` drops them too, so removing it changes no line
 * (measured; the `trimStart` row below stands in for it).
 */
const MERMAID_PARSER_SABOTAGE = [
  // Bug 0409's regression: the preamble read before Mermaid's acceptance, so a block Mermaid accepts
  // and the walk misreads is reported.
  // Natively the outcome table is the engine's (finding 5956), so the row makes the same edit there,
  // by name, as the line map's rows below do.
  ['ok-wins', null, null, null, 'ok-wins', 'ok-wins'],
  [
    'dom-shim',
    'mermaid-js/mermaid-worker.mjs',
    'if (!(key in globalThis))',
    'if (false)',
    'dom-shim',
  ],
  // The line map's four rows: natively the line map is the engine's (`mermaidLineMap`), so each
  // removes its behaviour there instead, by name (finding 4813): the mutant that makes the same edit
  // of `parser/mermaid-line-map.js` as stock's row.
  ['line-map/comment-leading-blanks', null, null, null, 'line-canary', 'comment-leading-blanks'],
  ['line-map/directive-collapse', null, null, null, 'line-canary', 'directive-collapse'],
  ['line-map/comment-removal', null, null, null, 'line-canary', 'comment-removal'],
  ['line-map/trim-start', null, null, null, 'line-canary', 'trim-start'],
  ['line-map/lexical-plus-one', null, null, null, 'line-canary', 'lexical-plus-one'],
]

function gateNode(script, mustSay, argv = []) {
  // `argv` lets ONE fixture file answer for several rows, each row running only
  // the scenario it is named for. Added when `check:integrity`'s four checks
  // were split out of a single `gates/formerly-waived` row — see `GATE_FOR`.
  const r = sh(process.execPath, [join('scripts', 'nonvacuity', script), ...argv])
  // Exit 1 is NOT sufficient on its own (bug 0109): node also exits 1 on an
  // unhandled throw, a syntax error, and a failed module resolution — and a
  // top-level import is resolved before the fixture's own try/catch can run, so
  // no amount of care inside the fixture closes that hole. Require the
  // fixture's own sentinel (`bad-<name>:`, which every fixture prints) as proof
  // it actually reached its reporting path.
  const sentinel = `${script.replace(/\.mjs$/, '')}:`
  const spoke = r.out.includes(sentinel)
  if (!spoke) {
    return {
      ok: false,
      code: r.code,
      out: r.out,
      detail: `exit ${r.code} but no "${sentinel}" output — the fixture never printed its sentinel`,
    }
  }
  // The fixture scripts exit 1 only on the intended violation (2 = unexpected
  // error, 0 = vacuous), so require exactly 1.
  if (r.code !== 1) {
    return { ok: false, code: r.code, out: r.out, detail: `exit ${r.code} (${mustSay})` }
  }
  // ...and it must name the rule the gate claims. Proving the fixture RAN is not
  // proving the RIGHT rule fired: where a preset bundles several checks, any of
  // them satisfies "it exited 1", so the named rule could be deleted with the
  // gate still green (bug 0110). `mustSay` used to be display-only.
  if (!r.out.includes(mustSay)) {
    return {
      ok: false,
      code: r.code,
      out: r.out,
      detail: `exit 1 but never named "${mustSay}" — the fixture failed for some other reason`,
    }
  }
  return { ok: true, code: r.code, out: r.out, detail: `exit ${r.code} (${mustSay})` }
}

// --- Harness self-check: a crashed fixture must NOT read as a detected violation ---
// The harness proves every gate; this proves the harness.
//
// Each stub below dies a *different* way, and all three exit 1 without printing a
// sentinel — the exact three modes bug 0109 names. `gateNode` must reject every
// one. Rejection alone is not enough to assert: a stub that exits 0 is also
// rejected, so an emptied stub would "pass" while proving nothing (that was this
// self-check's own first defect, found in review). The stub must be shown to have
// really crashed — `code === 1` — *and* been rejected. That makes the stub
// contents load-bearing: empty one and this goes red.
const SELFTEST = join(repoRoot, 'scripts', 'nonvacuity', '__selftest_crash__.mjs')
const SELFTEST_STUBS = [
  // Relative, so no published-package name can ever accidentally satisfy it.
  ['unresolvable import', "import x from './__selftest_absent__.mjs'\nconsole.log(x)\n"],
  ['syntax error', 'const = = =\n'],
  ['top-level throw', "throw new Error('selftest')\n"],
]
// A stub that runs perfectly, prints its sentinel and exits 1 — but for a
// different rule than the gate names. It must be rejected too: liveness is not
// identity (bug 0110). This one exits 1 on purpose, so it is asserted separately
// from the three crash stubs above.
const SELFTEST_WRONG_RULE =
  "console.error('__selftest_crash__: detected something, but not what was asked')\nprocess.exit(1)\n"
function gateHarnessSelfCheck() {
  const bad = []
  // Liveness: three crash modes, each exiting 1 without ever printing a sentinel.
  for (const [label, source] of SELFTEST_STUBS) {
    const res = withProbe(SELFTEST, source, () =>
      gateNode('__selftest_crash__.mjs', 'self-check stub'),
    )
    if (res.ok !== false || res.code !== 1) {
      bad.push(`${label} → ok=${String(res.ok)} exit=${String(res.code)}`)
    }
  }
  // Identity: a stub that runs, speaks and exits 1 — for the wrong rule.
  const wrong = withProbe(SELFTEST, SELFTEST_WRONG_RULE, () =>
    gateNode('__selftest_crash__.mjs', 'the/rule-that-was-asked-for'),
  )
  if (wrong.ok !== false || wrong.code !== 1) {
    bad.push(`wrong rule → ok=${String(wrong.ok)} exit=${String(wrong.code)}`)
  }
  const modes = SELFTEST_STUBS.length + 1
  return {
    ok: bad.length === 0,
    status:
      bad.length === 0
        ? 'OK (rejects a crashed or mis-firing fixture)'
        : 'FAILED (accepted a crashed or mis-firing fixture)',
    detail:
      bad.length === 0
        ? `all ${modes} modes rejected — 3 crashes with no sentinel, 1 exiting 1 for the wrong rule`
        : `ACCEPTED a bad stub — the gateNode assertions are broken (bugs 0109/0110): ${bad.join(' · ')}`,
  }
}
rmSync(SELFTEST, { force: true })

const gates = [
  ['harness self-check', gateHarnessSelfCheck],
  ['gate coverage', () => gateCoverage()],
  ['arch (root rules)', gateArch],
  ['arch/md-one-link-resolver', gateArchOneLinkResolver],
  ['arch/md-layers-point-down', gateArchMdLayersPointDown],
  ['arch/md-rules-import-only-the-root', gateArchMdRulesRootOnly],
  ['arch/one-code-block-tag-comparison', gateArchOneTagComparison],
  ['arch/md-one-html-attribute-reader', gateArchOneHtmlAttributeReader],
  ['internal arch', gateInternalArch],
  ['arch/no-new-kernel-registry', gateNoNewKernelRegistry],
  ['family re-export (index)', gateFamilyReExportIndex],
  ['family re-export (crossvalidate)', gateFamilyReExportCrossvalidate],
  ['family re-export (aggregation)', gateFamilyReExportAggregation],
  ['family kernel-imports emptied', gateFamilyKernelImportsEmptied],
  ['baseline', gateBaseline],
  ['diagram', gateDiagram],
  ['spec', gateSpec],
  ['crossval', () => gateNode('bad-crossval.mjs', 'crossval/diagram-completeness')],
  // Bug 0238. Drives the KERNEL's suppress-then-promote path through `eess-md`,
  // which does not fork `applyFilters` — as `-mermaid`, `-gherkin` and
  // `-crossvalidate` do not. Claimed under `check:corpus` because that gate runs
  // eess-md rules over this repo's corpus: if the promotion regressed, any
  // reason-free waiver in a corpus document would silently suppress a real corpus
  // finding and the gate would still print green. `eess-ts` has its own copy of
  // the behaviour and its own test; this row is the four dialects' half, which
  // nothing covered until now — the whole kernel suite stayed green with the
  // promotion deleted.
  [
    'corpus/undocumented-waiver',
    () => gateNode('bad-undocumented-waiver.mjs', 'promoted[states no reason]'),
  ],
  ['crossval/gherkin-ts', () => gateNode('bad-gherkin-ts.mjs', 'crossval/scenario-tests-resolve')],
  ['crossval/md-ts', () => gateNode('bad-md-ts.mjs', 'crossval/adr-citations-resolve')],
  // Bug 0400: the real check-crossval.mjs over ADRs that cite no test, via EESS_CROSSVAL_ADR_ROOT.
  [
    'crossval/adr-citations-empty',
    () => gateNode('bad-crossval-adr-empty.mjs', 'crossval/adr-citations-resolve'),
  ],
  // Plan 0096: md↔gherkin/md↔mermaid dogfood bindings. Both presets share one
  // ruleId across multiple failure submodes, so each fixture asserts on
  // message, not just ruleId — mustSay here is still the ruleId (gateNode's
  // own substring check), the submode discrimination happens inside the
  // fixture itself, matching bad-crossval.mjs's precedent.
  [
    'crossval/md-gherkin',
    () => gateNode('bad-md-gherkin.mjs', 'crossval/scenario-citations-resolve'),
  ],
  ['crossval/md-mermaid', () => gateNode('bad-md-mermaid.mjs', 'crossval/embedded-diagram')],
  // Plan 0214 / bug 0210: fixture tier; tableErAgree has no production consumer here.
  ['crossval/md-mermaid-er', () => gateNode('bad-md-mermaid-er.mjs', 'crossval/table-er-agree')],
  // Plan 0145 (proposal 005): strong tier from day one — drives the real
  // check-crossval.mjs via EESS_CROSSVAL_GHERKIN_ROOT, not a rebuilt copy.
  // One fixture, three rule ids (its own row count below matches).
  [
    'crossval/scenario-exemption-stale',
    () => gateNode('bad-crossval-gherkin-e2e.mjs', 'crossval/scenario-exemption-stale'),
  ],
  [
    'crossval/scenarios-covered-e2e',
    () => gateNode('bad-crossval-gherkin-e2e.mjs', 'crossval/scenarios-covered'),
  ],
  ['corpus/adr', () => gateNode('bad-adr.mjs', 'adr/valid-tiers')],
  // Bug 0292: a table in a blockquote reaches the model, so its row is checked.
  ['corpus/adr-nested-table', () => gateNode('bad-adr-nested.mjs', 'nested-table: clause')],
  [
    'corpus/state-in-vocabulary-bugs',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_state.md',
        [...STATE_PROBE_HEAD, '- **State:** Drfat'],
        'corpus/state-in-vocabulary-bugs',
        "'Drfat' (State, line 5) does not resolve against the vocabulary",
      ),
  ],
  [
    'corpus/state-in-vocabulary-plans',
    () =>
      gateCorpusStateProbe(
        'plans',
        '__nonvacuity_probe_state.md',
        [...STATE_PROBE_HEAD, '- **State:** Fixed'],
        'corpus/state-in-vocabulary-plans',
        "'Fixed' (State, line 5) does not resolve against the vocabulary",
      ),
  ],
  // Plan 0469: `haveField`. A live bug with no State reds the gate; one with two is a conflict.
  [
    'corpus/state-present',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_no_state.md',
        [...STATE_PROBE_HEAD, 'No State line here.'],
        'corpus/state-present',
        'no State field (read as bold)',
      ),
  ],
  [
    'corpus/state-present-conflict',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_two_states.md',
        [...STATE_PROBE_HEAD, '- **State:** Draft', '- **State:** Ready'],
        'corpus/state-present',
        "State is given twice (line 5 'Draft', line 6 'Ready'); keep one",
      ),
  ],
  // Plan 0505: the State is read inside `## Status`; one written below `## Symptom` is reported.
  [
    'corpus/state-present-outside-status',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_state_outside.md',
        [...STATE_PROBE_HEAD, 'Open.', '', '## Symptom', '', '- **State:** Draft'],
        'corpus/state-present',
        'State at line 9 is outside the "Status" section (region)',
      ),
  ],
  [
    // Plan 0486: the dogfood rule reds a closed record left in a live folder.
    'corpus/closed-records-sit-in-done-folders',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_closed_live.md',
        [...STATE_PROBE_HEAD, '- **State:** Fixed'],
        'corpus/closed-records-sit-in-done-folders',
        'should not exist',
      ),
  ],
  [
    // Plan 0486: the plans lane of the same rule (its two halves are an `or()`, and each must red).
    'corpus/closed-records-plans',
    () =>
      gateCorpusStateProbe(
        'plans',
        '__nonvacuity_probe_closed_live_plan.md',
        [...STATE_PROBE_HEAD, '- **State:** Done'],
        'corpus/closed-records-sit-in-done-folders',
        'should not exist',
      ),
  ],
  [
    // Plan 0486, ADR-021: a record whose State cannot be read is undecided under the selector-position
    // rule, and reported on THAT rule's id, not dropped (and not only by `corpus/state-present`).
    'corpus/closed-records-undecided',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_closed_undecided.md',
        [...STATE_PROBE_HEAD, '- **State:** Fixed', '- **State:** Draft'],
        'corpus/closed-records-sit-in-done-folders',
        "State is given twice (line 5 'Fixed', line 6 'Draft'); keep one",
      ),
  ],
  // Plan 0495: `agreeWithFolder`, one row per lane's done-folder rule. An open State in a done folder
  // belongs outside it (F2); a done-folder record with no State is F4; a proposal reads its header.
  [
    'corpus/done-folders-hold-done-values-plans',
    () =>
      gateCorpusStateProbe(
        'plans/completed',
        '__nonvacuity_probe_done_folder_draft.md',
        [...STATE_PROBE_HEAD, '- **State:** Draft'],
        'corpus/done-folders-hold-done-values-plans',
        'wrong folder: `Draft` (State, line 5) belongs outside work/plans/completed/**',
      ),
  ],
  [
    'corpus/done-folders-hold-done-values-bugs',
    () =>
      gateCorpusStateProbe(
        'bugs/fixed',
        '__nonvacuity_probe_done_folder_no_state.md',
        [...STATE_PROBE_HEAD, 'No State line here.'],
        'corpus/done-folders-hold-done-values-bugs',
        "is in Fixed's folders and has no State field (read as bold)",
      ),
  ],
  [
    'corpus/done-folders-hold-done-values-proposals',
    // Both done folders, so the `rejected/` arm (added with its first record, proposal 018) is
    // pinned here and not only by `check:ledger`, which sees open values alone.
    () => {
      const promoted = gateCorpusStateProbe(
        'proposals/promoted',
        '__nonvacuity_probe_done_folder_proposal.md',
        ['# A probe', '', '- **State:** Draft', '', '## Body'],
        'corpus/done-folders-hold-done-values-proposals',
        'wrong folder: `Draft` (State, line 3) belongs outside work/proposals/promoted/**',
      )
      const rejected = gateCorpusStateProbe(
        'proposals/rejected',
        '__nonvacuity_probe_done_folder_proposal_rejected.md',
        ['# A probe', '', '- **State:** Promoted', '', '## Body'],
        'corpus/done-folders-hold-done-values-proposals',
        'wrong folder: `Promoted` (State, line 3) belongs in work/proposals/promoted/**',
      )
      return { ok: promoted.ok && rejected.ok, detail: `${promoted.detail}; ${rejected.detail}` }
    },
  ],
  [
    'corpus/state-in-a-form-not-read',
    () =>
      gateCorpusStateProbe(
        'bugs',
        '__nonvacuity_probe_state_heading.md',
        ['# A probe', '', '## State: Drfat'],
        'corpus/state-in-vocabulary-bugs',
        'found `## State: Drfat` at line 3, in a form this rule does not read (heading)',
      ),
  ],
  // Three rows, one per rule the fixture must make fire. The fixture exits 0
  // unless ALL three do, so any one of them going quiet reddens all three rows —
  // and the gate list NAMES what is proven, instead of one row standing in for a
  // preset with three findings (bug 0110's lesson, applied to its own waiver).
  ['corpus/ledger/box', () => gateNode('bad-ledger.mjs', 'ledger/silent-open-box')],
  ['corpus/ledger/placement', () => gateNode('bad-ledger.mjs', 'ledger/state-folder-mismatch')],
  ['corpus/ledger/state', () => gateNode('bad-ledger.mjs', 'ledger/unknown-state')],
  // Bug 0131 round-2 review: before this row, no fixture in the ledger corpus
  // carried a `deferred→<home>` box at all, so `hasDeferredDisposedBox`
  // sabotaged to `return false` still left `bad-ledger.mjs` exiting 1 — its
  // only "protection" was this repo's own live corpus incidentally carrying a
  // deferred box, which would silently vanish the day that box got resolved.
  ['corpus/ledger/deferred-lie', () => gateNode('bad-ledger.mjs', 'ledger/deferred-none-lie')],
  // Plan 0454: a box mark no one declared, and a near-GFM box, each at its own line.
  [
    'corpus/ledger/undeclared-mark',
    () => gateNode('bad-ledger.mjs', 'md/undeclared-box-mark · 0007-undeclared-mark.md:10'),
  ],
  ['corpus/ledger/tilde-is-open', gateLedgerTildeIsOpen],
  // Plan 0481: every document under work/ is claimed by exactly one selection.
  ['corpus/ledger/unclaimed-document', gateLedgerUnclaimed],
  ['corpus/ledger/claimed-twice', gateLedgerClaimedTwice],
  [
    'corpus/ledger/malformed-box',
    () => gateNode('bad-ledger.mjs', 'md/malformed-box · 0008-malformed-box.md:10'),
  ],
  // Bug 0286: three rows, one per route — a fix for one does not touch the others. Route A is an
  // existing finding that fails to appear, so its token is one only this fixture's document can print.
  [
    'corpus/ledger/fenced-example',
    () =>
      gateNode('bad-ledger-fences.mjs', 'fenced-example: silent box reported', ['fenced-example']),
  ],
  [
    'corpus/ledger/unterminated-fence',
    () => gateNode('bad-ledger-fences.mjs', 'ledger/unterminated-fence', ['unterminated-fence']),
  ],
  [
    'corpus/ledger/state-in-code',
    () => gateNode('bad-ledger-fences.mjs', 'ledger/state-in-code', ['state-in-code']),
  ],
  // Bug 0120: a State line outside the header the gate reads is reported where it is.
  [
    'corpus/ledger/state-outside-header',
    () =>
      gateNode('bad-ledger-fences.mjs', 'ledger/state-outside-header', ['state-outside-header']),
  ],
  // Plan 0405: one row per declaration finding. The ten share the rule's id, so each row's
  // token is the scenario name the fixture prints only when THAT finding is on THAT file.
  [
    'corpus/declared-block/label-near-miss',
    () => gateNode('bad-declared-block.mjs', 'label-near-miss: reported on', ['label-near-miss']),
  ],
  [
    'corpus/declared-block/section-near-miss',
    () =>
      gateNode('bad-declared-block.mjs', 'section-near-miss: reported on', ['section-near-miss']),
  ],
  [
    'corpus/declared-block/reference-declaration',
    () =>
      gateNode('bad-declared-block.mjs', 'reference-declaration: reported on', [
        'reference-declaration',
      ]),
  ],
  [
    'corpus/declared-block/empty-declaration',
    () =>
      gateNode('bad-declared-block.mjs', 'empty-declaration: reported on', ['empty-declaration']),
  ],
  [
    'corpus/declared-block/unread-label',
    () => gateNode('bad-declared-block.mjs', 'unread-label: reported on', ['unread-label']),
  ],
  [
    'corpus/declared-block/formatted-label',
    () => gateNode('bad-declared-block.mjs', 'formatted-label: reported on', ['formatted-label']),
  ],
  [
    'corpus/declared-block/annotated-child',
    () => gateNode('bad-declared-block.mjs', 'annotated-child: reported on', ['annotated-child']),
  ],
  [
    'corpus/declared-block/inner-label',
    () => gateNode('bad-declared-block.mjs', 'inner-label: reported on', ['inner-label']),
  ],
  [
    'corpus/declared-block/stands-alone',
    () => gateNode('bad-declared-block.mjs', 'stands-alone: reported on', ['stands-alone']),
  ],
  [
    'corpus/declared-block/nested-declaration',
    () =>
      gateNode('bad-declared-block.mjs', 'nested-declaration: reported on', ['nested-declaration']),
  ],
  // Plan 0412: one row per failure the code-block parse must report. The instrument rows share one
  // rule id, so each row's token is the scenario name the fixture prints only when THAT finding fired.
  [
    'corpus/code-block-parse/invalid-verdict',
    () => gateNode('bad-code-block-parse.mjs', 'invalid-verdict: reported', ['invalid-verdict']),
  ],
  [
    'corpus/code-block-parse/malformed-verdict',
    () =>
      gateNode('bad-code-block-parse.mjs', 'malformed-verdict: reported', ['malformed-verdict']),
  ],
  [
    'corpus/code-block-parse/zero-blocks',
    () => gateNode('bad-code-block-parse.mjs', 'zero-blocks: reported', ['zero-blocks']),
  ],
  [
    'corpus/code-block-parse/no-markdown',
    () => gateNode('bad-code-block-parse.mjs', 'no-markdown: reported', ['no-markdown']),
  ],
  [
    'corpus/code-block-parse/no-identity',
    () => gateNode('bad-code-block-parse.mjs', 'no-identity: reported', ['no-identity']),
  ],
  [
    'corpus/code-block-parse/no-canaries',
    () => gateNode('bad-code-block-parse.mjs', 'no-canaries: reported', ['no-canaries']),
  ],
  [
    'corpus/code-block-parse/canary-valid',
    () => gateNode('bad-code-block-parse.mjs', 'canary-valid: reported', ['canary-valid']),
  ],
  [
    'corpus/code-block-parse/parser-hangs',
    () => gateNode('bad-code-block-parse.mjs', 'parser-hangs: reported', ['parser-hangs']),
  ],
  [
    'corpus/code-block-parse/parser-throws',
    () => gateNode('bad-code-block-parse.mjs', 'parser-throws: reported', ['parser-throws']),
  ],
  [
    'corpus/code-block-parse/dropped-block',
    () => gateNode('bad-code-block-parse.mjs', 'dropped-block: reported', ['dropped-block']),
  ],
  [
    'corpus/code-block-parse/capitalised-tag',
    () => gateNode('bad-code-block-parse.mjs', 'capitalised-tag: reported', ['capitalised-tag']),
  ],
  [
    'corpus/code-block-parse/unrecognised-verdict',
    () =>
      gateNode('bad-code-block-parse.mjs', 'unrecognised-verdict: reported', [
        'unrecognised-verdict',
      ]),
  ],
  [
    'corpus/code-block-parse/forged-facts',
    () => gateNode('bad-code-block-parse.mjs', 'forged-facts: reported', ['forged-facts']),
  ],
  [
    'corpus/code-block-parse/canary-may-pass',
    () => gateNode('bad-code-block-parse.mjs', 'canary-may-pass: reported', ['canary-may-pass']),
  ],
  [
    'corpus/code-block-parse/sync-overrun',
    () => gateNode('bad-code-block-parse.mjs', 'sync-overrun: reported', ['sync-overrun']),
  ],
  [
    'corpus/code-block-parse/cannot-be-excluded',
    () =>
      gateNode('bad-code-block-parse.mjs', 'cannot-be-excluded: reported', ['cannot-be-excluded']),
  ],
  // Plan 0413: Mermaid's own parser. Each row's token is the scenario name the fixture prints only
  // when THAT finding fired; the instrument rows share one rule id (bug 0110's class).
  [
    'corpus/mermaid-parser/mid-body',
    () => gateNode('bad-mermaid-parser.mjs', 'mid-body: reported', ['mid-body']),
  ],
  [
    'corpus/mermaid-parser/trailing-comment',
    () => gateNode('bad-mermaid-parser.mjs', 'trailing-comment: reported', ['trailing-comment']),
  ],
  [
    'corpus/mermaid-parser/empty',
    () => gateNode('bad-mermaid-parser.mjs', 'empty: reported', ['empty']),
  ],
  [
    'corpus/mermaid-parser/no-kind',
    () => gateNode('bad-mermaid-parser.mjs', 'no-kind: reported', ['no-kind']),
  ],
  [
    'corpus/mermaid-parser/unclosed-frontmatter',
    () =>
      gateNode('bad-mermaid-parser.mjs', 'unclosed-frontmatter: reported', [
        'unclosed-frontmatter',
      ]),
  ],
  [
    'corpus/mermaid-parser/misspelt',
    () => gateNode('bad-mermaid-parser.mjs', 'misspelt: reported', ['misspelt']),
  ],
  [
    'corpus/mermaid-parser/zenuml',
    () => gateNode('bad-mermaid-parser.mjs', 'zenuml: reported', ['zenuml']),
  ],
  [
    'corpus/mermaid-parser/missing-peer',
    () => gateNode('bad-mermaid-parser.mjs', 'missing-peer: reported', ['missing-peer']),
  ],
  [
    'corpus/mermaid-parser/missing-dependency',
    () =>
      gateNode('bad-mermaid-parser.mjs', 'missing-dependency: reported', ['missing-dependency']),
  ],
  [
    'corpus/mermaid-parser/early-exit',
    () => gateNode('bad-mermaid-parser.mjs', 'early-exit: reported', ['early-exit']),
  ],
  [
    'corpus/mermaid-parser/out-of-range',
    () => gateNode('bad-mermaid-parser.mjs', 'out-of-range: reported', ['out-of-range']),
  ],
  [
    'corpus/mermaid-parser/unreadable',
    () => gateNode('bad-mermaid-parser.mjs', 'unreadable: reported', ['unreadable']),
  ],
  [
    'corpus/mermaid-parser/loaded-not-declared',
    () =>
      gateNode('bad-mermaid-parser.mjs', 'loaded-not-declared: reported', ['loaded-not-declared']),
  ],
  [
    'corpus/mermaid-parser/stops-throwing',
    () => gateNode('bad-mermaid-parser.mjs', 'stops-throwing: reported', ['stops-throwing']),
  ],
  [
    'corpus/mermaid-parser/non-parse-throw',
    () => gateNode('bad-mermaid-parser.mjs', 'non-parse-throw: reported', ['non-parse-throw']),
  ],
  [
    'corpus/mermaid-parser/non-result',
    () => gateNode('bad-mermaid-parser.mjs', 'non-result: reported', ['non-result']),
  ],
  [
    'corpus/mermaid-parser/unclosed-directive',
    () =>
      gateNode('bad-mermaid-parser.mjs', 'unclosed-directive: reported', ['unclosed-directive']),
  ],
  [
    'corpus/mermaid-parser/missing-jsdom',
    () => gateNode('bad-mermaid-parser.mjs', 'missing-jsdom: reported', ['missing-jsdom']),
  ],
  [
    'corpus/mermaid-parser/hang',
    () => gateNode('bad-mermaid-parser.mjs', 'hang: reported', ['hang']),
  ],
  // The mechanism removed from the BUILT package (dist/ is untracked, and the next build restores
  // it if a run is killed): each row passes when the fixture goes red on a block that is fine.
  ...MERMAID_PARSER_SABOTAGE.map(([row, file, from, to, scenario, mutant]) => [
    `corpus/mermaid-parser/${row}`,
    mutant === undefined
      ? () =>
          withRewrittenFile(
            join(repoRoot, 'packages', 'mermaid', 'dist', file),
            (text) => text.replace(from, to),
            () => gateNode('bad-mermaid-parser.mjs', `${scenario}: reported`, [scenario]),
          )
      : () => {
          const r = withEngineMutant(MERMAID_MUTANTS, mutant, () =>
            gateNode('bad-mermaid-parser.mjs', `${scenario}: reported`, [scenario]),
          )
          const took = tookMutant(r.out ?? '', mutant)
          // Taken, the row says what stock's says; not taken, it fails and says so.
          return {
            ...r,
            ok: r.ok && took,
            detail: took ? r.detail : `${r.detail}, but the engine did not take ${mutant}`,
          }
        },
  ]),
  // Bug 0131 follow-up (six-persona review): the fold's zero-examined guard
  // must actually reach `honestyAtClose`'s `headerViolations` lane, not just
  // its detection logic — a regression back to hand-rolled iteration (or an
  // unconditional `.expectEmpty()`) would leave the three rows above green
  // while this one silently stopped meaning anything.
  [
    'corpus/ledger/dead-selector',
    () => gateNode('bad-ledger-dead-selector.mjs', 'examined zero units'),
  ],
  // Bug 0284: a half-declared vocabulary (`states` without `terminalStates`) produced NO
  // finding — the closing token the author added was never terminal, so its record's open
  // box passed. The rows above assert that rule ids fire, and cannot see an absence; this
  // one asserts the refusal, and that the remedy it names reports the box.
  [
    'corpus/ledger/half-vocabulary',
    () => gateNode('bad-ledger-vocabulary.mjs', 'without `terminalStates`'),
  ],
  // The reverse check (bug 0121): a work/ subdirectory no LANES entry claims,
  // but which carries State:-shaped records, must fail loudly — not silently
  // widen the "not scanned" gap the way work/proposals/** did for two rounds.
  [
    'corpus/ledger/uncovered-lane',
    () => gateNode('bad-lane-coverage.mjs', 'ledger/uncovered-lane'),
  ],
  // The reverse of honesty-at-close: an OPEN record that is secretly finished.
  // Its two controls (work-in-progress, and a correctly closed record) are the
  // load-bearing part — see the fixture's header for why the conjunction is what
  // gets asserted rather than "every box ticked".
  [
    'corpus/ledger/finished-not-closed',
    () => gateNode('bad-finished-not-closed.mjs', 'ledger/finished-not-closed'),
  ],
  // Bug 0444: a record whose state sits under a label the preset does not read,
  // and a call that reads no state at all, are each a finding, not a skip.
  [
    'corpus/ledger/state-under-another-label',
    () =>
      gateNode('bad-ledger-label.mjs', 'ledger/state-under-another-label', ['under-another-label']),
  ],
  [
    'corpus/ledger/no-readable-state',
    () => gateNode('bad-ledger-label.mjs', 'ledger/no-readable-state', ['no-readable-state']),
  ],
  // Bug 0465: a corpus root that matches no file, beside a live one, is refused.
  ['corpus/dead-root', () => gateNode('bad-corpus-dead-root.mjs', 'corpus/dead-root refused')],
  // Bug 0131 round 3: a corruption scoped to ONE lane (not the whole corpus)
  // must still fail loudly — the first version of this check summed
  // done-items across every lane before comparing to zero, so a single-lane
  // corruption hid behind any other lane's nonzero count.
  [
    'corpus/ledger/lane-done-vacuous',
    () => gateNode('bad-lane-done-vacuous.mjs', 'ledger/lane-done-vacuous'),
  ],
  // Bug 0127: converted from a rebuilt-rule fixture to driving the
  // production `scripts/check-corpus.mjs` directly. Two rows, one per
  // routing region bug 0086 split `broken` into — a single probe cannot
  // prove the other region's spread is still wired.
  ['corpus/links/site', gateCorpusLinksSite],
  ['corpus/links/html', gateCorpusHtmlLinks],
  ['corpus/links/repo-native', gateCorpusLinksRepoNative],
  ['corpus/links/work-root', gateCorpusWorkRoot],
  // Bug 0086's review round: check-corpus.mjs's directory-link routing
  // (which region gets resolveDirectories) must fail closed on an
  // unclassified root and default-deny an unrecognised one — both were
  // demonstrated live to fail open under the previous design.
  [
    'corpus/link-routing',
    () => gateNode('bad-corpus-link-routing.mjs', 'corpus/link-routing-fails-closed'),
  ],
  // Bug 0127: converted from a rebuilt-rule fixture to driving the
  // production script, matching the links gates above.
  ['corpus/pointers', gateCorpusPointers],
  // Bug 0254: the third pointer class. Its own row because `gateCoverage()` is
  // per-rule-id, and this class emitted nothing at all before the fix.
  ['corpus/pointers/ambiguous', gateCorpusPointerAmbiguous],
  // Bug 0255: a directive that cannot apply now says so. Its own row because the
  // report is a stderr diagnostic, which no rule-id-based fixture can see.
  // Bug 0108: the map's Lanes table is bound to the real directories. Two rows,
  // one per direction — the rule emits two ids and `rule-id coverage` requires
  // each to be asserted by a fixture.
  ['corpus/lanes-match-directories/missing-row', gateCorpusLaneMissingRow],
  ['corpus/lanes-match-directories/row-unresolved', gateCorpusLaneRowUnresolved],
  ['corpus/lane-table-unreadable/decoy', gateCorpusLaneDecoyTable],
  ['emitter/one-dead-check', gateCorpusOneDeadCheck],
  // The other two hand-assembled gates, on their default paths — ADR-014's row
  // names all three, and only `check:corpus` had a fixture before plan 0263.
  ['emitter/ledger-dead-check', gateLedgerDeadCheck],
  ['emitter/bare-builder-reds-the-cli', gateBareBuilderRedsEveryCliDoor],
  ['emitter/mermaid-bare-builder-reds-the-cli', gateMermaidBareBuilder],
  ['emitter/remedy-remediates', () => gateNode('bad-emitter-remedies.mjs', 'emitter/source-empty')],
  ['emitter/release-dead-check', gateReleaseDeadCheck],
  ['corpus/exclusion-inert', gateCorpusInertExclusion],
  // The other half of 0255. A separate row because the production script cannot
  // exercise it — every gate here calls `.rule({ id })`, so there is no id-less
  // caller to plant a probe against. Enforcement review measured the hole:
  // deleting the whole no-id block left the row above green.
  [
    'corpus/exclusion-inert/no-id',
    () => gateNode('bad-inert-exclusion-no-id.mjs', 'exclusion/no-rule-id-is-reported'),
  ],
  // Bug 0233: an exclusion that suppresses every violation a rule found is a configuration
  // finding unless the rule declares `.expectAllExcluded()`; asserted by the rule's id and the
  // finding's words, with the declared rule as the control.
  ['exclusion/all-excluded', () => gateNode('bad-all-excluded.mjs', 'nonvacuity/all-excluded')],
  // The two `applyFilters` copies must answer alike. Bug 0255 is the fourth
  // recorded incident of a fix landing on one copy (plan 0188), and reviewing
  // its own fix found the same defect twice more: the ts copy missed both
  // diagnostics, then its wording diverged once hand-ported. Per-bug porting
  // failed three times on one bug, so this makes a divergence fail the build.
  // Measured against all three real defects.
  [
    'engine/applyfilters-parity',
    () => gateNode('bad-applyfilters-parity.mjs', 'engine/applyfilters-parity'),
  ],
  // Bug 0249's review, I3: the `work/**` root probe above is a LINK probe, and
  // links are gated in frozen documents too — so it stays green through the one
  // mutation that stops examining the region's 445 pointers. A pointer probe in
  // the widened root is what separates "reachable" from "examined".
  ['corpus/pointers/work-root', gateCorpusWorkPointer],
  ['corpus/record-number-unique', gateCorpusRecordNumberFlat],
  ['corpus/record-number-unique/directory-form', gateCorpusRecordNumberDirForm],
  // Plans 0541 and 0542: record mentions, every unlinked one red. Plan 0542, Phase 9 replaced the
  // base-era rows one for one, in place, so no other fixture changes shard.
  ['corpus/record-mention/plain', gateRecordMentionPlain],
  ['corpus/record-mention/remedy-no-record', gateRecordMentionRemedyNoRecord],
  ['corpus/record-mention/remedy-in-range', gateRecordMentionRemedyInRange],
  ['corpus/record-mention/done-folder', gateRecordMentionDoneFolder],
  ['corpus/record-mention/committed', () => gateRecordMentionCommitted(false)],
  ['corpus/record-mention/target-crossed', gateRecordMentionTargetCrossed],
  ['corpus/record-mention/unread', gateRecordMentionUnread],
  ['corpus/record-mention/waiver-line', () => gateRecordMentionWaiver('line')],
  ['corpus/record-mention/waiver-block', () => gateRecordMentionWaiver('block')],
  ['corpus/record-mention/waiver-html', () => gateRecordMentionWaiver('html')],
  ['corpus/record-mention/target-title-link', gateRecordMentionTargetTitleLink],
  ['corpus/record-mention/target-empty', gateRecordMentionTargetEmpty],
  ['corpus/record-mention/committed-done', () => gateRecordMentionCommitted(true)],
  // Bug 0249's review, I2: `frozen` is the gate's only subtraction and had no
  // guard. Runs a copy of the real script with the list widened — the unit test
  // proves the classifier, only this proves the gate calls it.
  ['corpus/frozen-scope', gateCorpusFrozenScope],
  // Bug 0675: the two other refusals to start, each a finding under its own id.
  ['corpus/unclassified-root', gateCorpusUnclassifiedRoot],
  ['corpus/site-resolves-directories', gateCorpusSiteResolvesDirectories],
  // Plan 0142 (closing bug 0141): proposal→plan linkage, built on the
  // gateCorpusProbe shape from day one.
  ['arch/one-fence-reader (packages)', () => gateFenceReader(PROBE_FENCE_PKG, 'packages/md/src')],
  ['arch/one-fence-reader (scripts)', () => gateFenceReader(PROBE_FENCE_SCRIPT, 'scripts')],
  ['corpus/proposal-plan-linkage', gateCorpusProposalUncited],
  ['corpus/proposal-ruling-behind-a-fence', gateCorpusProposalRulingBehindFence],
  ['corpus/proposal-ruling-unparseable', gateCorpusRulingUnparseable],
  ['corpus/proposal-board-ruling', gateCorpusProposalBoardRuling],
  ['corpus/proposal-board-missing', gateCorpusBoardMissing],
  ['corpus/proposal-board-unreadable', gateCorpusBoardUnreadable],
  ['corpus/proposal-board-examined-nothing', gateCorpusBoardExaminedNothing],
  ['corpus/proposal-missing-from-board', gateCorpusProposalMissingFromBoard],
  ['corpus/proposal-board-row-unresolved', gateCorpusBoardRowUnresolved],
  ['corpus/proposal-number-duplicated', gateCorpusProposalNumberDuplicated],
  ['corpus/accepted-denominator-empty', gateCorpusAcceptedDenominatorEmpty],
  ['corpus/proposal-criteria', gateCorpusProposalCriteria],
  ['corpus/proposal-criteria-depth', gateCorpusProposalCriteriaDepth],
  ['corpus/proposal-criteria-empty', gateCorpusProposalCriteriaEmpty],
  ['corpus/docs-only-owner', gateCorpusDocsOnlyOwner],
  ['corpus/promoted-names-no-owner', gateCorpusPromotedNamesNoOwner],
  ['corpus/promoted-not-dispatchable', gateCorpusPromotedNotDispatchable],
  ['corpus/promoted-has-held-asks', gateCorpusPromotedHasHeldAsks],
  ['corpus/proposal-implements-discriminates', gateCorpusProposalImplementsDiscriminates],
  ['corpus/plan-implements-unparseable', gateCorpusPlanImplementsUnparseable],
  ['corpus/plan-implements-unresolved', gateCorpusPlanImplementsUnresolved],
  // Plan 0427: the repository's own Mermaid gate.
  ['mermaid-parses/manifesto-break', gateMermaidParsesManifestoBreak],
  ['mermaid-parses/stale-exclusion', gateMermaidParsesStaleExclusion],
  ['mermaid-parses/no-block', gateMermaidParsesNoBlock],
  ['mermaid-parses/dot-directory', gateMermaidParsesDotDirectory],
  ['mermaid-parses/unsafe-path', gateMermaidParsesUnsafePath],
  ['mermaid-parses/untracked', gateMermaidParsesUntracked],
  ['mermaid-parses/deleted-file', gateMermaidParsesDeletedFile],
  // Plan 0448: `check:bun-load`'s breaks that need no Bun — the input half, the
  // guard's own no-Bun findings, and the static read of its CI job. Its Bun
  // breaks run as the guard's `--self-test` in the `bun-load` CI job;
  // `gateCoverage` pins their ids. Each row's `mustSay` is the line only its own
  // scenario's assertion prints (bug 0110), never the fixture's sentinel.
  [
    'bun-load/stale-exclusion',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: inputs \u2014 bun-load/stale-exclusion reported',
        ['bun-load/stale-exclusion'],
      ),
  ],
  [
    'bun-load/stale-on-import',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: inputs \u2014 bun-load/stale-on-import reported',
        ['bun-load/stale-on-import'],
      ),
  ],
  [
    'bun-load/empty-or-private',
    () =>
      gateNode('bad-bun-load.mjs', 'bad-bun-load: inputs \u2014 bun-load/empty reported', [
        'bun-load/empty-or-private',
      ]),
  ],
  [
    'bun-load/missing-workspace',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: inputs \u2014 bun-load/missing-workspace reported',
        ['bun-load/missing-workspace'],
      ),
  ],
  [
    'bun-load/npm-cross-check',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: inputs \u2014 bun-load/npm-cross-check reported',
        ['bun-load/npm-cross-check'],
      ),
  ],
  [
    'bun-load/no-bun',
    () =>
      gateNode('bad-bun-load.mjs', 'bad-bun-load: inputs \u2014 bun-load/no-bun reported', [
        'bun-load/no-bun',
      ]),
  ],
  [
    'bun-load/no-version-pin',
    () =>
      gateNode('bad-bun-load.mjs', 'bad-bun-load: inputs \u2014 bun-load/no-version-pin reported', [
        'bun-load/no-version-pin',
      ]),
  ],
  [
    'bun-load/unreadable-exports',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: inputs \u2014 bun-load/unreadable-exports reported',
        ['bun-load/unreadable-exports'],
      ),
  ],
  [
    'bun-load/ci-job-missing',
    () =>
      gateNode('bad-bun-load.mjs', 'bad-bun-load: bun-load CI job \u2014 has no `bun-load` job', [
        'bun-load/ci-job-missing',
      ]),
  ],
  [
    'bun-load/ci-if',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: bun-load CI job \u2014 the `bun-load` job has an `if:`',
        ['bun-load/ci-if'],
      ),
  ],
  [
    'bun-load/ci-continue-on-error',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: bun-load CI job \u2014 sets `continue-on-error`',
        ['bun-load/ci-continue-on-error'],
      ),
  ],
  [
    'bun-load/ci-needs',
    () =>
      gateNode('bad-bun-load.mjs', 'bad-bun-load: bun-load CI job \u2014 has `needs:`', [
        'bun-load/ci-needs',
      ]),
  ],
  [
    'bun-load/ci-guard-missing',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: bun-load CI job \u2014 does not run `npm run check:bun-load`\n',
        ['bun-load/ci-guard-missing'],
      ),
  ],
  [
    'bun-load/ci-step-if',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: bun-load CI job \u2014 a step of the `bun-load` job has an `if:`',
        ['bun-load/ci-step-if'],
      ),
  ],
  [
    'bun-load/ci-self-test-missing',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: bun-load CI job \u2014 does not run `npm run check:bun-load -- --self-test`',
        ['bun-load/ci-self-test-missing'],
      ),
  ],
  [
    'bun-load/ci-version-file',
    () =>
      gateNode(
        'bad-bun-load.mjs',
        'bad-bun-load: bun-load CI job \u2014 does not install Bun from `.bun-version`',
        ['bun-load/ci-version-file'],
      ),
  ],
  ['corpus/adr-extends/one-way', gateCorpusExtendsOneWay],
  ['corpus/adr-extends/list-item', gateCorpusExtendsListItem],
  ['corpus/adr-extends/every-label-removed', gateCorpusExtendsEveryLabelRemoved],
  // Plan 0406: one fixture row per finding cause and shape, each asserting its exact
  // finding set, so a dropped or an extra finding both fail it.
  [
    'corpus/linked-back/live-no-link-back',
    () =>
      gateNode('bad-linked-back.mjs', 'live-no-link-back: exactly as expected', [
        'live-no-link-back',
      ]),
  ],
  [
    'corpus/linked-back/frozen-target',
    () => gateNode('bad-linked-back.mjs', 'frozen-target: exactly as expected', ['frozen-target']),
  ],
  [
    'corpus/linked-back/outside-roots',
    () => gateNode('bad-linked-back.mjs', 'outside-roots: exactly as expected', ['outside-roots']),
  ],
  [
    'corpus/linked-back/not-markdown',
    () => gateNode('bad-linked-back.mjs', 'not-markdown: exactly as expected', ['not-markdown']),
  ],
  [
    'corpus/linked-back/ignored',
    () => gateNode('bad-linked-back.mjs', 'ignored: exactly as expected', ['ignored']),
  ],
  [
    'corpus/linked-back/missing',
    () => gateNode('bad-linked-back.mjs', 'missing: exactly as expected', ['missing']),
  ],
  [
    'corpus/linked-back/directory',
    () => gateNode('bad-linked-back.mjs', 'directory: exactly as expected', ['directory']),
  ],
  [
    'corpus/linked-back/self',
    () => gateNode('bad-linked-back.mjs', 'self: exactly as expected', ['self']),
  ],
  [
    'corpus/linked-back/external',
    () => gateNode('bad-linked-back.mjs', 'external: exactly as expected', ['external']),
  ],
  [
    'corpus/linked-back/all-frozen',
    () => gateNode('bad-linked-back.mjs', 'all-frozen: exactly as expected', ['all-frozen']),
  ],
  [
    'corpus/linked-back/mixed-frozen',
    () => gateNode('bad-linked-back.mjs', 'mixed-frozen: exactly as expected', ['mixed-frozen']),
  ],
  [
    'corpus/linked-back/green-control',
    () => gateNode('bad-linked-back.mjs', 'green-control: exactly as expected', ['green-control']),
  ],
  [
    'corpus/linked-back/fence',
    () => gateNode('bad-linked-back.mjs', 'fence: exactly as expected', ['fence']),
  ],
  [
    'corpus/linked-back/selector-pin',
    () => gateNode('bad-linked-back.mjs', 'selector-pin: exactly as expected', ['selector-pin']),
  ],
  // Second-round branch review's own mutation matrix: several of
  // proposal-ruling.mjs's exported behaviors (last-Ruling-wins scoping, the
  // markdown-link Implements form, fence-blindness, multi-Implements
  // rejection) survived being mutated away with all the end-to-end probes
  // above still green — none of them individually exercises every shape.
  // Direct module-level assertions, the corpus-link-routing.mjs shape.
  [
    'corpus/proposal-ruling-module',
    () => gateNode('bad-proposal-ruling.mjs', 'proposal-ruling/module-behavior'),
  ],
  // One row per release rule, asserting rule AND element as an exact set:
  // neutering the changed-package correspondence still emits its rule id (for the
  // ghost declaration instead of the undeclared package), so a rule-name
  // assertion passes a gate that no longer checks anything.
  //
  // Plus a fourth row for the impure SHELL, which the pure fixture cannot see.
  // Measured while fixing 0106: the core caught 11 of 11 mutations and the shell
  // 0 of 7 — including deleting its `process.exit(1)`, leaving a gate that
  // reports every violation and fails no build.
  [
    'release/needs-changeset',
    () => gateNode('bad-release.mjs', 'release/changed-package-needs-changeset'),
  ],
  [
    'release/names-real-package',
    () => gateNode('bad-release.mjs', 'release/changeset-names-real-package'),
  ],
  ['release/unparseable', () => gateNode('bad-release.mjs', 'release/unparseable-changeset')],
  // Bug 0184. The only release rule guarding an IRREVERSIBLE effect: npm refuses
  // to re-publish a version, so a break shipped as a patch is permanent.
  [
    'release/breaking-needs-major',
    () => gateNode('bad-release.mjs', 'release/breaking-needs-major'),
  ],
  // Bug 0185. A break announced only on the package that broke reaches adopters
  // of its dependents as a patch whose changelog says "Updated dependencies".
  [
    'release/break-names-dependents',
    () => gateNode('bad-release.mjs', 'release/break-names-dependents'),
  ],
  [
    'release/gate-fails-the-build',
    () => gateNode('bad-release-e2e.mjs', 'release/changed-package-needs-changeset'),
  ],
  ['review-harness', () => gateNode('bad-review-harness.mjs', 'foreign-project token')],
  ['work/numbers', () => gateNode('bad-numbers.mjs', 'duplicate number across lanes')],
  // The gates that used to be waived. ONE fixture file, six subjects — they share
  // a shape (sabotage a real file, run the real gate, assert it fails), so they
  // stay in one file rather than six git-spawning ones. But they get a row EACH,
  // because a row is what `gateCoverage()` counts and what a reader audits.
  //
  // They used to share a single row called `gates/formerly-waived`, and review
  // measured what that cost: `check:integrity` runs four checks, so a new check
  // inside it was invisible to `gateCoverage()` by construction — the raw-NUL
  // guard could be deleted with this harness still printing `gate coverage — OK`.
  // The doctrine under `GATE_FOR` had said so all along; four `check:*` scripts
  // were pointing at this one row in violation of it.
  [
    'integrity/phantom-dep',
    () =>
      gateNode('bad-waived-gates.mjs', 'integrity/phantom-dep red on its own subject', [
        'integrity/phantom-dep',
      ]),
  ],
  [
    'integrity/stale-output',
    () =>
      gateNode('bad-waived-gates.mjs', 'integrity/stale-output red on its own subject', [
        'integrity/stale-output',
      ]),
  ],
  [
    'integrity/source-text',
    () =>
      gateNode('bad-waived-gates.mjs', 'integrity/source-text red on its own subject', [
        'integrity/source-text',
      ]),
  ],
  [
    'integrity/source-text-utf8',
    () =>
      gateNode('bad-waived-gates.mjs', 'integrity/source-text-utf8 red on its own subject', [
        'integrity/source-text-utf8',
      ]),
  ],
  [
    'integrity/leftover-probe',
    () =>
      gateNode('bad-waived-gates.mjs', 'integrity/leftover-probe red on its own subject', [
        'integrity/leftover-probe',
      ]),
  ],
  [
    'guardrails/generic-error',
    () =>
      gateNode('bad-waived-gates.mjs', 'guardrails/generic-error red on its own subject', [
        'guardrails/generic-error',
      ]),
  ],
  [
    'guardrails/no-inline-logic',
    () =>
      gateNode('bad-waived-gates.mjs', 'guardrails/no-inline-logic red on its own subject', [
        'guardrails/no-inline-logic',
      ]),
  ],
  [
    'guardrails/no-stubs',
    () =>
      gateNode('bad-waived-gates.mjs', 'guardrails/no-stubs red on its own subject', [
        'guardrails/no-stubs',
      ]),
  ],
  [
    'guardrails/no-empty-bodies',
    () =>
      gateNode('bad-waived-gates.mjs', 'guardrails/no-empty-bodies red on its own subject', [
        'guardrails/no-empty-bodies',
      ]),
  ],
  [
    'guardrails/no-copy-paste',
    () =>
      gateNode('bad-waived-gates.mjs', 'guardrails/no-copy-paste red on its own subject', [
        'guardrails/no-copy-paste',
      ]),
  ],
  // The one `check:guardrails` row that does NOT plant a probe under
  // `packages/*/src` — plan 0237, and the reason is the rule's own subject.
  // This repo's dialect source IS eess (55 of 141 `eess-ts` files import the
  // kernel at runtime, measured), so the rule examines every module there and
  // can fire on none. A `ruleFiles` wide enough to green the gate over that
  // source would exempt everything that could fire, and the green would be a
  // tautology presented as dogfood. The fixture drives an ADOPTER-shaped
  // project both ways instead. Filed under this gate as its closest owner, the
  // way `engine/applyfilters-parity` is filed under `check:arch`.
  [
    'guardrails/no-verdict-outside-rules',
    () => gateNode('bad-verdict-outside-rules.mjs', 'no-verdict-outside-rules', ['rule']),
  ],
  // A SECOND row for the second finding this preset arm produces, not a wider
  // claim on the first. Bug 0240's lesson, re-learned here: a QA review emptied
  // `ruleFilesFindings` and the single row above still exited 1, because it only
  // ever exercised the rule id. One row per finding, or a finding can be deleted
  // behind a green gate.
  [
    'guardrails/rule-files-matches-nothing',
    () => gateNode('bad-verdict-outside-rules.mjs', 'rule-files-matches-nothing', ['dead-entry']),
  ],
  [
    'surface/undocumented-export',
    () =>
      gateNode('bad-waived-gates.mjs', 'surface/undocumented-export red on its own subject', [
        'surface/undocumented-export',
      ]),
  ],
  [
    'surface/suffix-twin',
    () =>
      gateNode('bad-waived-gates.mjs', 'surface/suffix-twin red on its own subject', [
        'surface/suffix-twin',
      ]),
  ],
  [
    'surface/suffix-twin-of-a-method',
    () =>
      gateNode('bad-waived-gates.mjs', 'surface/suffix-twin-of-a-method red on its own subject', [
        'surface/suffix-twin-of-a-method',
      ]),
  ],
  // Plan 0686, task 76 (ADR-027 clause 3): a builder method no description holds and an edited
  // generated method are the two its row asks for; the rest are the gate's other ways to fail. Each
  // plants its defect in the texts the gate reads, and touches no file.
  [
    'api/builder-method-undescribed',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/builder-method-undescribed reported', [
        'api/builder-method-undescribed',
      ]),
  ],
  [
    'api/step-without-a-kind',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/step-without-a-kind reported', [
        'api/step-without-a-kind',
      ]),
  ],
  [
    'api/description-edited',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/description-edited reported', [
        'api/description-edited',
      ]),
  ],
  [
    'api/description-missing',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/description-missing reported', [
        'api/description-missing',
      ]),
  ],
  [
    'api/step-class-unrecorded',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/step-class-unrecorded reported', [
        'api/step-class-unrecorded',
      ]),
  ],
  [
    'api/recorded-and-not-exported',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/recorded-and-not-exported reported', [
        'api/recorded-and-not-exported',
      ]),
  ],
  [
    'api/builder-in-another-form',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/builder-in-another-form reported', [
        'api/builder-in-another-form',
      ]),
  ],
  [
    'api/type-without-a-word',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/type-without-a-word reported', [
        'api/type-without-a-word',
      ]),
  ],
  [
    'api/word-that-says-less',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/word-that-says-less reported', [
        'api/word-that-says-less',
      ]),
  ],
  [
    'api/type-without-a-name',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/type-without-a-name reported', [
        'api/type-without-a-name',
      ]),
  ],
  [
    'api/asked-of-what-is-not-described',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/asked-of-what-is-not-described reported', [
        'api/asked-of-what-is-not-described',
      ]),
  ],
  [
    'api/exception-stale',
    () => gateNode('bad-api.mjs', 'bad-api: api/exception-stale reported', ['api/exception-stale']),
  ],
  [
    'api/doc-no-python-author-reads',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/doc-no-python-author-reads reported', [
        'api/doc-no-python-author-reads',
      ]),
  ],
  [
    'api/generated-method-edited',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/generated-method-edited reported', [
        'api/generated-method-edited',
      ]),
  ],
  [
    'api/element-differs',
    () => gateNode('bad-api.mjs', 'bad-api: api/element-differs reported', ['api/element-differs']),
  ],
  [
    'api/elements-the-engine-does-not-say',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/elements-the-engine-does-not-say reported', [
        'api/elements-the-engine-does-not-say',
      ]),
  ],
  [
    'api/element-not-described',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/element-not-described reported', [
        'api/element-not-described',
      ]),
  ],
  [
    'api/element-held-by-a-test-that-holds-nothing',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/element-held-by-a-test-that-holds-nothing reported', [
        'api/element-held-by-a-test-that-holds-nothing',
      ]),
  ],
  [
    'api/element-field-without-a-word',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/element-field-without-a-word reported', [
        'api/element-field-without-a-word',
      ]),
  ],
  [
    'api/host-without-a-dialect',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/host-without-a-dialect reported', [
        'api/host-without-a-dialect',
      ]),
  ],
  [
    'api/not-yet-stale',
    () => gateNode('bad-api.mjs', 'bad-api: api/not-yet-stale reported', ['api/not-yet-stale']),
  ],
  [
    'api/not-yet-without-a-home',
    () =>
      gateNode('bad-api.mjs', 'bad-api: api/not-yet-without-a-home reported', [
        'api/not-yet-without-a-home',
      ]),
  ],
  [
    'docs-code/fence-does-not-compile',
    () =>
      gateNode('bad-waived-gates.mjs', 'docs-code/fence-does-not-compile red on its own subject', [
        'docs-code/fence-does-not-compile',
      ]),
  ],
  [
    'docs-code/changeset-migration-does-not-compile',
    () =>
      gateNode(
        'bad-waived-gates.mjs',
        'docs-code/changeset-migration-does-not-compile red on its own subject',
        ['docs-code/changeset-migration-does-not-compile'],
      ),
  ],
  [
    'docs-code/changeset-side-effect-import',
    () =>
      gateNode(
        'bad-waived-gates.mjs',
        'docs-code/changeset-side-effect-import red on its own subject',
        ['docs-code/changeset-side-effect-import'],
      ),
  ],
  [
    'docs-code/root-doc-fence',
    () =>
      gateNode('bad-waived-gates.mjs', 'docs-code/root-doc-fence red on its own subject', [
        'docs-code/root-doc-fence',
      ]),
  ],
  [
    'docs-code/migration-page-fence',
    () =>
      gateNode('bad-waived-gates.mjs', 'docs-code/migration-page-fence red on its own subject', [
        'docs-code/migration-page-fence',
      ]),
  ],
  [
    'integrity/leftover-probe-changeset',
    () =>
      gateNode(
        'bad-waived-gates.mjs',
        'integrity/leftover-probe-changeset red on its own subject',
        ['integrity/leftover-probe-changeset'],
      ),
  ],
  [
    'examples/does-not-compile',
    () =>
      gateNode('bad-waived-gates.mjs', 'examples/does-not-compile red on its own subject', [
        'examples/does-not-compile',
      ]),
  ],
  ...LOAD_BEARING_ROWS,
  ['examples/md-mention-fix-exactly-one', gateMentionFixExactlyOne],
  ['examples/md-a-renamed-reference-is-red', gateARenamedReferenceIsRed],
  ['examples/md-an-empty-name-is-not-judged', gateAnEmptyNameIsNotJudged],
  ['examples/md-keep-backticks-is-read', gateKeepBackticksIsRead],
  ['examples/md-code-groups-exclude-a-forged-span', gateCodeGroupsExcludeAForgedSpan],
  ['examples/md-load-bearing-reds-on-a-cross-read', gateExamplesMdLoadBearingRedsOnCrossRead],
  [
    'examples/md-load-bearing-reds-on-an-orphan-folder',
    gateExamplesMdLoadBearingRedsOnOrphanFolder,
  ],
  ['examples/md-load-bearing-reds-on-a-weak-clean-test', gateExamplesMdLoadBearingRedsOnAWeakClean],
  ['examples/md-load-bearing-reds-on-a-nested-example', gateExamplesMdLoadBearingRedsOnNested],
  [
    'examples/md-load-bearing-names-a-failing-clean-test',
    gateExamplesMdLoadBearingNamesAFailingCleanTest,
  ],
  ['arch/examples-md-uses-a-block', gateExamplesMdUsesABlock],
  ['arch/examples-md-public-blocks-only', gateExamplesMdPublicBlocksOnly],
  ['arch/examples-md-no-hand-built-rules', gateExamplesMdNoHandBuiltRules],
  ['arch/examples-md-no-rule-constructors', gateExamplesMdNoRuleConstructors],
  [
    'vacuity-matrix',
    () =>
      gateNode(
        'bad-vacuity-matrix.mjs',
        '__synthetic_fail_open__() (builder) is fail-open with no KNOWN_FAIL_OPEN entry',
      ),
  ],
  // Bug 0403: the matrix's sibling-dialect half — a sibling constructor that passes over its empty
  // input, and an export that is neither probed nor accounted for, must each fail the build.
  [
    'vacuity-matrix/sibling-fail-open',
    () =>
      gateNode(
        'bad-vacuity-matrix-sibling.mjs',
        '@nielspeter/eess-md::docs (sibling) is fail-open with no KNOWN_FAIL_OPEN entry',
        ['sibling-fail-open'],
      ),
  ],
  [
    'vacuity-matrix/unaccounted-export',
    () =>
      gateNode(
        'bad-vacuity-matrix-sibling.mjs',
        '@nielspeter/eess-md::vocabulary is exported and neither probed nor listed',
        ['unaccounted'],
      ),
  ],
  [
    'vacuity-matrix/stale-entry',
    () =>
      gateNode(
        'bad-vacuity-matrix-sibling.mjs',
        '@nielspeter/eess-md::noSuchExport is listed but not exported',
        ['stale-entry'],
      ),
  ],
  [
    'vacuity-matrix/probe-crash',
    () =>
      gateNode(
        'bad-vacuity-matrix-sibling.mjs',
        '@nielspeter/eess-md::docs (sibling) threw for a reason other than a configuration finding',
        ['probe-crash'],
      ),
  ],
  // Plan 0542: appended, not placed with the rows above, so no other fixture changes shard.
  ['corpus/record-mention/ts-archunit-skipped', gateRecordMentionTsArchunit],
  ['corpus/record-mention/left-out', gateRecordMentionLeftOut],
  // Plan 0542, Phase 9's review: appended, so no other fixture changes shard.
  ['corpus/record-mention/target-elsewhere', gateRecordMentionTargetElsewhere],
  ['corpus/record-mention/waiver-target', () => gateRecordMentionWaiver('target')],
  ['corpus/record-mention/key-shared', gateRecordMentionKeyShared],
  // Plan 0556: appended, so no other fixture changes shard.
  [
    'corpus/record-number-in-title/differs',
    () =>
      gateRecordNumberInTitle(
        '0996-probe.md',
        '# Bug 0995: a probe titled with another number\n',
        'the path says 0996 and the title says 0995',
      ),
  ],
  [
    'corpus/record-number-in-title/path',
    () =>
      gateRecordNumberInTitle(
        'probe-without-a-number.md',
        '# Bug 0994: a probe whose file name holds no number\n',
        'probe-without-a-number.md holds no value the path pattern reads',
      ),
  ],
  [
    'corpus/record-number-in-title/lanes',
    () =>
      gateRecordNumberInTitle(
        '0993-probe.md',
        '# Bug 0993: a probe in a folder no title lane selects\n',
        'should not exist',
        { dir: LANE_PROBE_DIR, relDir: LANE_PROBE_REL, id: 'corpus/record-number-in-title-lanes' },
      ),
  ],
  // Bug 0136: a dead fragment, one row per routing region, appended so no other fixture changes
  // shard. The site row's slug is GitHub-valid and VitePress-dead, so it reds only if the site's
  // profile really passes VitePress's rule; the repo row's is dead under GitHub's, the default.
  ['corpus/links/fragment-site', () => gateCorpusFragment('site')],
  ['corpus/links/fragment-repo', () => gateCorpusFragment('repo')],
  // Bug 0575: a fragment on what the corpus did not load, appended so no other fixture changes
  // shard. One probe from the repo region, outside the gate's roots: the root README.md's anchors,
  // a line past the end of package.json, the README.md of packages/md/ as a directory's page, and a
  // fragment package.json cannot hold. Each payload, and the summary's "not judged" count, must fire,
  // so emptying any one reader reds the row; one probe keeps it to one gate run.
  ['corpus/links/fragment-reach', gateCorpusFragmentReach],
  // Bug 0600's gate check, appended so no other fixture changes shard.
  ['corpus/record-mention/skipped-unread', gateRecordMentionSkippedUnread],
  // Plan 0624's import-edge rules, appended so no other fixture changes shard.
  ['arch/md-one-field-reading', gateArchOneFieldReading],
  // ADR-024 (plan 0632): a text corpus's waivers are read from its registered text. The witness is
  // the promoted undocumented-waiver finding, which only parsing the registered text produces.
  // Appended so no other fixture changes shard.
  [
    'source-text/registered-waiver-read',
    () => gateNode('bad-text-corpus-waiver.mjs', 'source-text/registered-waiver-read'),
  ],
  // Bug 0548: the one row that proves `check:corpus`'s terminal exit statement, now that the corpus
  // rows run the json path alone. Appended so no other fixture changes shard.
  ['corpus/terminal-exit', gateCorpusTerminalExit],
  // Bug 0548's review: the ADR check through the production script. Appended for the same reason.
  ['corpus/adr-production', gateCorpusAdrProduction],
  // Plan 0662: the in-process corpus runs' two falsifiers. Appended for the same reason.
  ['corpus/in-process-leak-caught', gateCorpusInProcessLeakCaught],
  ['corpus/in-process-throw-is-harness-error', gateCorpusInProcessThrowIsHarnessError],
  // Bug 0666: the parse memo stays warm across in-process runs. Appended for the same reason.
  ['corpus/in-process-memo-warm', gateCorpusInProcessMemoWarm],
]

// --- Coverage: every check:* in the validate chain has a gate, or a stated waiver ---
// The gate list is hand-maintained, so deleting a row was a silent, green change
// — the same class as a vacuous gate, one level up (bug 0110). Waivers are
// explicit and must say why.
// Only STRUCTURAL waivers remain. The three `'no-gate-yet'` entries that used to
// live here — `check:integrity`, `check:examples`, `check:docs-code` — were a
// permission slip, and measurably so: replacing `check-docs-code.mjs` with a
// four-line script that always exits 0 left this harness printing
// `gate coverage — OK` and `no fixture is silently green`. A gate deleted
// outright, and the meta-gate green.
//
// All three now have one (`bad-waived-gates.mjs`). "Not yet" is not a category
// this list accepts: a check that cannot be shown to fail is worth less than no
// check, and that argument does not stop applying at the harness.
const NO_GATE_NEEDED = {
  'check:fast':
    'a subset chain — runs integrity + release + corpus + spec + arch + family, ' +
    'each gated on its own and each in validate on its own',
  'check:nonvacuity': 'this harness',
}
// A check:* script may run several presets, and one gate row proves only the one
// preset its fixture violates. Mapping a script to a single row therefore
// over-claims: `check:crossval` ran five presets against one row and printed
// "every check:* accounted for" while the ADR↔test direction — the subject of
// bug 0104 — could be emptied and stay green. So the value is a LIST, and it is
// the list a reader can audit against the script. Bug 0112 tracks the three
// presets still uncovered.
const GATE_FOR = {
  // `eess-ts check arch.rules.ts arch.internal.rules.ts` — two rule files, two rows.
  //
  // `engine/applyfilters-parity` is claimed here because `check:arch` is the gate
  // that runs `eess-ts`'s FORK of `applyFilters` — the copy that has now been
  // missed three times on one bug (0255, and plan 0188's three earlier
  // incidents). It equally guards the kernel copy every other check runs, so the
  // claim is narrower than the gate; it is filed under the script whose engine
  // would otherwise have no witness that it still matches the kernel's.
  'check:arch': [
    'arch/examples-md-public-blocks-only',
    'arch/examples-md-uses-a-block',
    'arch/examples-md-no-hand-built-rules',
    'arch/examples-md-no-rule-constructors',
    'emitter/bare-builder-reds-the-cli',
    'arch (root rules)',
    'arch/md-one-link-resolver',
    'arch/md-one-field-reading',
    'arch/md-layers-point-down',
    'arch/md-rules-import-only-the-root',
    'arch/one-code-block-tag-comparison',
    'arch/md-one-html-attribute-reader',
    'internal arch',
    'arch/one-fence-reader (packages)',
    'arch/one-fence-reader (scripts)',
    'arch/no-new-kernel-registry',
    'engine/applyfilters-parity',
    // Bug 0233: the rules of `check:arch` exclude by `.excluding()`, and four of them exclude
    // every finding they make, declared; this row proves an undeclared one is a finding.
    'exclusion/all-excluded',
  ],
  'check:family': [
    'family re-export (index)',
    'family re-export (crossvalidate)',
    'family re-export (aggregation)',
    'family kernel-imports emptied',
  ],
  'check:baseline': ['baseline'],
  'check:diagram': ['diagram', 'emitter/mermaid-bare-builder-reds-the-cli'],
  // `emitter/remedy-remediates` drives the kernel's `finishPreset` directly and
  // runs no `check:*` script, so the claim here is narrower than the gate — the
  // same shape as `engine/applyfilters-parity` under `check:arch` above, and
  // filed for the same reason: `check:vacuity` is the gate that answers for the
  // emitter surface, and without this row that fixture would have no gate to
  // witness.
  //
  // It does NOT stand in for the matrix. A review asked whether listing two
  // fixtures lets one be deleted with the row still non-empty; the answer is
  // that the matrix's own coverage is held by its `EMITTER_PROBES` entries —
  // six of them, one per emitter id, including the fifth added here — not by
  // this row's length.
  'check:vacuity': [
    'vacuity-matrix',
    'vacuity-matrix/sibling-fail-open',
    'vacuity-matrix/unaccounted-export',
    'vacuity-matrix/stale-entry',
    'vacuity-matrix/probe-crash',
    'emitter/remedy-remediates',
  ],
  'check:spec': ['spec'],
  'check:crossval': [
    'crossval',
    'crossval/gherkin-ts',
    'crossval/md-ts',
    'crossval/adr-citations-empty',
    'crossval/scenario-exemption-stale',
    'crossval/scenarios-covered-e2e',
    'crossval/md-gherkin',
    'crossval/md-mermaid',
    // Plan 0214 — FIXTURE tier: no production rule calls tableErAgree.
    'crossval/md-mermaid-er',
  ],
  // `source-text/registered-waiver-read` drives `corpusFromText` and the kernel's waiver scan
  // directly and runs no `check:*` script. It is filed here, narrower than the gate, because
  // `check:corpus` is the gate whose eess-md rules run through that scan (ADR-024).
  'check:corpus': [
    'source-text/registered-waiver-read',
    'corpus/record-number-unique',
    'corpus/record-number-unique/directory-form',
    'corpus/record-mention/plain',
    'corpus/record-mention/remedy-no-record',
    'corpus/record-mention/remedy-in-range',
    'corpus/record-mention/done-folder',
    'corpus/record-mention/committed',
    'corpus/record-mention/target-crossed',
    'corpus/record-mention/unread',
    'corpus/record-mention/skipped-unread',
    'corpus/record-mention/waiver-line',
    'corpus/record-mention/waiver-block',
    'corpus/record-mention/waiver-html',
    'corpus/record-mention/target-title-link',
    'corpus/record-mention/target-empty',
    'corpus/record-mention/committed-done',
    'corpus/record-mention/ts-archunit-skipped',
    'corpus/record-mention/left-out',
    'corpus/record-mention/target-elsewhere',
    'corpus/record-mention/waiver-target',
    'corpus/record-mention/key-shared',
    'corpus/record-number-in-title/differs',
    'corpus/record-number-in-title/path',
    'corpus/record-number-in-title/lanes',
    'corpus/state-present',
    'corpus/state-present-conflict',
    'corpus/state-present-outside-status',
    'corpus/closed-records-sit-in-done-folders',
    'corpus/closed-records-undecided',
    'corpus/closed-records-plans',
    'corpus/done-folders-hold-done-values-plans',
    'corpus/done-folders-hold-done-values-bugs',
    'corpus/done-folders-hold-done-values-proposals',
    'corpus/state-in-vocabulary-bugs',
    'corpus/state-in-vocabulary-plans',
    'corpus/state-in-a-form-not-read',
    'corpus/dead-root',
    'corpus/undocumented-waiver',
    'corpus/adr',
    'corpus/adr-nested-table',
    'corpus/links/site',
    'corpus/links/html',
    'corpus/links/fragment-site',
    'corpus/links/fragment-repo',
    'corpus/links/fragment-reach',
    'corpus/terminal-exit',
    'corpus/adr-production',
    'corpus/in-process-leak-caught',
    'corpus/in-process-throw-is-harness-error',
    'corpus/in-process-memo-warm',
    'corpus/links/repo-native',
    'corpus/links/work-root',
    'corpus/link-routing',
    'corpus/pointers',
    'corpus/pointers/ambiguous',
    'corpus/lanes-match-directories/missing-row',
    'corpus/lanes-match-directories/row-unresolved',
    'corpus/lane-table-unreadable/decoy',
    'emitter/one-dead-check',
    'corpus/exclusion-inert',
    'corpus/exclusion-inert/no-id',
    'corpus/pointers/work-root',
    'corpus/frozen-scope',
    'corpus/unclassified-root',
    'corpus/site-resolves-directories',
    'corpus/proposal-plan-linkage',
    'corpus/proposal-ruling-behind-a-fence',
    'corpus/proposal-ruling-unparseable',
    'corpus/proposal-board-ruling',
    'corpus/proposal-board-missing',
    'corpus/proposal-board-unreadable',
    'corpus/proposal-board-examined-nothing',
    'corpus/proposal-missing-from-board',
    'corpus/proposal-board-row-unresolved',
    'corpus/proposal-number-duplicated',
    'corpus/accepted-denominator-empty',
    'corpus/proposal-criteria',
    'corpus/proposal-criteria-depth',
    'corpus/proposal-criteria-empty',
    'corpus/docs-only-owner',
    'corpus/promoted-names-no-owner',
    'corpus/promoted-not-dispatchable',
    'corpus/promoted-has-held-asks',
    'corpus/proposal-implements-discriminates',
    'corpus/plan-implements-unparseable',
    'corpus/plan-implements-unresolved',
    'corpus/proposal-ruling-module',
    // Plan 0405 — FIXTURE tier (bug 0127), and narrower than the gate: they prove the eess-md
    // builder `check:corpus` is written in reports each declaration finding, but no
    // production rule declares a block until plan 0406 dogfoods `areLabelled()`.
    'corpus/declared-block/label-near-miss',
    'corpus/declared-block/section-near-miss',
    'corpus/declared-block/reference-declaration',
    'corpus/declared-block/empty-declaration',
    'corpus/declared-block/unread-label',
    'corpus/declared-block/nested-declaration',
    'corpus/declared-block/annotated-child',
    'corpus/declared-block/inner-label',
    'corpus/declared-block/stands-alone',
    'corpus/declared-block/formatted-label',
    // Plan 0412 — FIXTURE tier (bug 0127): they prove the eess-md builder reports each failure of
    // a code-block parse. No production rule parses code blocks until plan 0413's dogfood gate.
    'corpus/code-block-parse/invalid-verdict',
    'corpus/code-block-parse/malformed-verdict',
    'corpus/code-block-parse/zero-blocks',
    'corpus/code-block-parse/no-markdown',
    'corpus/code-block-parse/no-identity',
    'corpus/code-block-parse/no-canaries',
    'corpus/code-block-parse/canary-valid',
    'corpus/code-block-parse/parser-hangs',
    'corpus/code-block-parse/parser-throws',
    'corpus/code-block-parse/dropped-block',
    'corpus/code-block-parse/capitalised-tag',
    'corpus/code-block-parse/unrecognised-verdict',
    'corpus/code-block-parse/forged-facts',
    'corpus/code-block-parse/canary-may-pass',
    'corpus/code-block-parse/sync-overrun',
    'corpus/code-block-parse/cannot-be-excluded',
    // Plan 0413 — FIXTURE tier (bug 0127), filed here beside plan 0412's rows for the same reason: no
    // production rule parses Mermaid until plan 0427's gate.
    'corpus/mermaid-parser/mid-body',
    'corpus/mermaid-parser/trailing-comment',
    'corpus/mermaid-parser/empty',
    'corpus/mermaid-parser/no-kind',
    'corpus/mermaid-parser/unclosed-frontmatter',
    'corpus/mermaid-parser/misspelt',
    'corpus/mermaid-parser/zenuml',
    'corpus/mermaid-parser/missing-peer',
    'corpus/mermaid-parser/missing-dependency',
    'corpus/mermaid-parser/early-exit',
    'corpus/mermaid-parser/out-of-range',
    'corpus/mermaid-parser/unreadable',
    'corpus/mermaid-parser/loaded-not-declared',
    'corpus/mermaid-parser/stops-throwing',
    'corpus/mermaid-parser/non-parse-throw',
    'corpus/mermaid-parser/non-result',
    'corpus/mermaid-parser/hang',
    'corpus/mermaid-parser/unclosed-directive',
    'corpus/mermaid-parser/missing-jsdom',
    'corpus/mermaid-parser/ok-wins',
    'corpus/mermaid-parser/dom-shim',
    'corpus/mermaid-parser/line-map/comment-leading-blanks',
    'corpus/mermaid-parser/line-map/directive-collapse',
    'corpus/mermaid-parser/line-map/comment-removal',
    'corpus/mermaid-parser/line-map/trim-start',
    'corpus/mermaid-parser/line-map/lexical-plus-one',
    // Plan 0406: the first two run the production script; the rest are FIXTURE tier.
    'corpus/adr-extends/one-way',
    'corpus/adr-extends/list-item',
    'corpus/adr-extends/every-label-removed',
    'corpus/linked-back/live-no-link-back',
    'corpus/linked-back/frozen-target',
    'corpus/linked-back/outside-roots',
    'corpus/linked-back/not-markdown',
    'corpus/linked-back/ignored',
    'corpus/linked-back/missing',
    'corpus/linked-back/directory',
    'corpus/linked-back/self',
    'corpus/linked-back/external',
    'corpus/linked-back/all-frozen',
    'corpus/linked-back/mixed-frozen',
    'corpus/linked-back/green-control',
    'corpus/linked-back/fence',
    'corpus/linked-back/selector-pin',
  ],
  'check:review-harness': ['review-harness'],
  'check:numbers': ['work/numbers'],
  'check:mermaid-parses': [
    'mermaid-parses/manifesto-break',
    'mermaid-parses/stale-exclusion',
    'mermaid-parses/no-block',
    'mermaid-parses/dot-directory',
    'mermaid-parses/unsafe-path',
    'mermaid-parses/untracked',
    'mermaid-parses/deleted-file',
  ],
  'check:bun-load': [
    'bun-load/stale-exclusion',
    'bun-load/stale-on-import',
    'bun-load/empty-or-private',
    'bun-load/missing-workspace',
    'bun-load/npm-cross-check',
    'bun-load/no-bun',
    'bun-load/no-version-pin',
    'bun-load/unreadable-exports',
    'bun-load/ci-job-missing',
    'bun-load/ci-if',
    'bun-load/ci-continue-on-error',
    'bun-load/ci-needs',
    'bun-load/ci-guard-missing',
    'bun-load/ci-step-if',
    'bun-load/ci-self-test-missing',
    'bun-load/ci-version-file',
  ],
  'check:ledger': [
    'emitter/ledger-dead-check',
    'corpus/ledger/box',
    'corpus/ledger/placement',
    'corpus/ledger/state',
    'corpus/ledger/deferred-lie',
    'corpus/ledger/undeclared-mark',
    'corpus/ledger/malformed-box',
    'corpus/ledger/tilde-is-open',
    'corpus/ledger/unclaimed-document',
    'corpus/ledger/claimed-twice',
    'corpus/ledger/dead-selector',
    'corpus/ledger/half-vocabulary',
    'corpus/ledger/uncovered-lane',
    'corpus/ledger/lane-done-vacuous',
    'corpus/ledger/finished-not-closed',
    'corpus/ledger/fenced-example',
    'corpus/ledger/unterminated-fence',
    'corpus/ledger/state-in-code',
    'corpus/ledger/state-outside-header',
    'corpus/ledger/state-under-another-label',
    'corpus/ledger/no-readable-state',
  ],
  'check:release': [
    'emitter/release-dead-check',
    'release/needs-changeset',
    'release/names-real-package',
    'release/unparseable',
    'release/breaking-needs-major',
    'release/break-names-dependents',
    'release/gate-fails-the-build',
  ],
  // One row per CHECK, not per script — the doctrine stated below `GATE_FOR`,
  // which `check:corpus`, `check:ledger`, `check:release`, `check:crossval` and
  // `check:family` already follow. `check:integrity`
  // did not: four checks behind one row named after harness history, so
  // `gateCoverage()` counted the script as accounted for while any check inside
  // it could be deleted silently. That is how the raw-NUL check nearly shipped
  // uncovered, and review pointed out the fixture's own comment diagnosed it
  // without fixing it. All five scenarios live in `bad-waived-gates.mjs`.
  'check:integrity': [
    'integrity/phantom-dep',
    'integrity/stale-output',
    'integrity/source-text',
    // The quiet half of the same check, its own row for the same reason the
    // others are separate rows: a NUL and invalid UTF-8 are different findings
    // with different remedies, and one row for both would let either be deleted
    // with the gate still green (bug 0247).
    'integrity/source-text-utf8',
    'integrity/leftover-probe',
    // A second leftover row, per ROOT rather than per rule. The row above plants
    // under `packages/core/src/`, so it proves the leftover rule and not the root
    // set — removing `.changeset` from `probeRoots` left it green while the
    // denominator fell 11 to 10 in silence. That root is the one whose leftover
    // `changeset version` would copy into six published CHANGELOGs.
    'integrity/leftover-probe-changeset',
  ],
  // One row per rule (bug 0240). One row for the whole preset let three of them be
  // emptied with the gate still green — the trap `GATE_FOR`'s own comment records
  // for `check:integrity`, unapplied one gate over.
  //
  // `no-inline-logic` joined in bug 0337, and its absence was the sharper version
  // of the same trap: the rule was missing from `check-guardrails.mjs`'s `OPTIONS`
  // as well, so the family whose silence WAS 0337 had neither a fixture nor a run.
  'check:guardrails': [
    'guardrails/no-inline-logic',
    'guardrails/generic-error',
    'guardrails/no-stubs',
    'guardrails/no-empty-bodies',
    'guardrails/no-copy-paste',
    'guardrails/no-verdict-outside-rules',
    'guardrails/rule-files-matches-nothing',
  ],
  'check:examples': [
    'examples/does-not-compile',
    ...LOAD_BEARING_ROWS.map(([name]) => name),
    'examples/md-mention-fix-exactly-one',
    'examples/md-a-renamed-reference-is-red',
    'examples/md-an-empty-name-is-not-judged',
    'examples/md-keep-backticks-is-read',
    'examples/md-code-groups-exclude-a-forged-span',
    'examples/md-load-bearing-reds-on-a-cross-read',
    'examples/md-load-bearing-reds-on-an-orphan-folder',
    'examples/md-load-bearing-reds-on-a-weak-clean-test',
    'examples/md-load-bearing-reds-on-a-nested-example',
    'examples/md-load-bearing-names-a-failing-clean-test',
  ],
  // Two rows, because the script scans several populations — `docs/` + package
  // READMEs, `.changeset/**`, and the repo-root docs (bug 0273) — and one row per
  // script cannot notice when one of them stops being scanned, which is exactly
  // how the changeset half was absent with this gate green.
  //
  // **The bound on that claim, stated because a testing review measured it.**
  // `gateCoverage()` asserts that each script has AT LEAST ONE row, so deleting
  // this second row along with its `gates` entry leaves the meta-gate green. Two
  // rows catch a population going dark; they do not catch someone removing the
  // row that watches it. That ceiling is the harness's, not this gate's.
  'check:docs-code': [
    'docs-code/fence-does-not-compile',
    'docs-code/changeset-migration-does-not-compile',
    'docs-code/changeset-side-effect-import',
    'docs-code/root-doc-fence',
    'docs-code/migration-page-fence',
  ],
  'check:api': [
    'api/builder-method-undescribed',
    'api/step-without-a-kind',
    'api/description-edited',
    'api/description-missing',
    'api/step-class-unrecorded',
    'api/recorded-and-not-exported',
    'api/builder-in-another-form',
    'api/type-without-a-word',
    'api/word-that-says-less',
    'api/type-without-a-name',
    'api/asked-of-what-is-not-described',
    'api/exception-stale',
    'api/doc-no-python-author-reads',
    'api/generated-method-edited',
    'api/element-differs',
    'api/elements-the-engine-does-not-say',
    'api/element-not-described',
    'api/element-field-without-a-word',
    'api/element-held-by-a-test-that-holds-nothing',
    'api/host-without-a-dialect',
    'api/not-yet-stale',
    'api/not-yet-without-a-home',
  ],
  // ADR-011 clause 1's gate, which blocks on the KERNEL ROOT (scenario 2 of the same probe), and
  // ADR-023 clause 2's, which blocks on every package: a suffix twin of a free export, and one of a
  // builder method.
  'check:surface': [
    'surface/undocumented-export',
    'surface/suffix-twin',
    'surface/suffix-twin-of-a-method',
  ],
}
// Rows that measure the harness itself rather than a check:* script. They are
// excluded from the count for the reason stated at the run loop below.
const INSTRUMENTS = new Set(['harness self-check', 'gate coverage'])
function gateCoverage() {
  const pkg = JSON.parse(readFileSync(join(repoRoot, 'package.json'), 'utf8'))
  const checks = Object.keys(pkg.scripts ?? {}).filter((k) => k.startsWith('check:'))
  const names = new Set(gates.map(([n]) => n))
  const problems = []

  // `ci.yml` runs every step of `validate` — CHECKED, not asserted.
  //
  // This function's own call site in `ci.yml` claimed it "proves every step of
  // validate runs here". It did not: it read `package.json` and never opened the
  // workflow, so the two lists could drift freely in the one direction that
  // matters. They had. `check:vacuity` — the gate that probes every published
  // check-constructor for fail-open — was in `validate` and absent from CI,
  // discovered by hand in PR #72's review, on a branch that rewrote the script it
  // runs. A meta-check that cannot see the drift it names is the defect this
  // repo exists to prevent, one level up from the gates it audits.
  //
  // BOTH directions are holes, and the sentence here used to say otherwise: "a
  // step in CI but not in `validate` is redundancy, not a hole." Falsified on
  // 2026-08-24. `test:matrix` was CI-only, a full local `npm run validate` went
  // green, and CI reded on a stale vacuity-classification row the ADR-011 branch
  // had left behind — so the author's evidence of readiness was silent about a
  // step that decides the merge. That is a local-only BLIND SPOT, the mirror of
  // the local-only gate (0129), and it costs the same thing: a green that does
  // not mean what the person reading it thinks.
  //
  // The old exemption said `test:matrix` "cannot join the pre-build suite because
  // it imports from `dist`". True of the pre-build suite; not true of `validate`,
  // which begins with `npm run build` — and `test:matrix` builds again itself. It
  // is in `validate` now, last, beside the other build-dependent step.
  const ciPath = join(repoRoot, '.github/workflows/ci.yml')
  const ci = readFileSync(ciPath, 'utf8')
  const validateSteps = String(pkg.scripts?.validate ?? '')
    .split('&&')
    .map((s) => s.trim().replace(/^npm run /, ''))
    .filter(Boolean)
  if (validateSteps.length === 0) problems.push('validate chain is empty or unreadable')
  // Token comparison, not substring. `validate.includes('npm run test')` is true
  // the moment `npm run test:matrix` is in the chain — so this loop, and the
  // reverse sweep below, both reported "covered" for the largest step in the
  // chain whether or not it was there. Measured after `test:matrix` was added:
  // deleting `npm run test &&` from `validate` produced NO finding in either
  // direction. A membership test that cannot distinguish `test` from
  // `test:matrix` is not a membership test.
  const ciSteps = new Set(
    [...ci.matchAll(/npm run ([a-z][\w:-]*)/g)].map((m) => m[1]).filter(Boolean),
  )
  for (const step of validateSteps) {
    const stepName = step.split(/\s+/)[0]
    if (stepName !== undefined && !ciSteps.has(stepName)) {
      problems.push(`validate runs "${step}" but .github/workflows/ci.yml does not`)
    }
  }
  // `test:matrix` is not a `check:*`, so it needs its own claimant on both paths.
  if (!ci.includes('test:matrix')) {
    problems.push('packages/ts test:matrix (the vacuity matrix) runs on no CI path')
  }
  if (!String(pkg.scripts?.validate ?? '').includes('test:matrix')) {
    problems.push(
      'packages/ts test:matrix runs in CI but not in `validate` — a local green would not see it',
    )
  }

  // The reverse sweep: any `npm run <script>` a CI step invokes must also have a
  // local claimant, or a full local green is silent about it.
  // Deliberately EMPTY. The first version listed `build` "by design", which
  // exempted nothing — `validate` begins with `npm run build`, so the membership
  // test already passed. ADR-009 rule 5 asks what would fail if a carve-out were
  // emptied; the answer was nothing, which means it was decoration reading as a
  // decision. If a CI-only step ever genuinely belongs here, add it WITH the
  // reason it cannot run locally.
  // `check:bun-load` (plan 0448): its probes need the Bun runtime, and ADR-001
  // keeps Bun out of this repository's toolchain ("local development on Node and
  // npm stays"), so `validate` cannot run it. Its no-Bun breaks are rows above,
  // its CI job is read by the check below, and its Bun breaks run as its own
  // `--self-test` in that job.
  const CI_ONLY_BY_DESIGN = new Set(['check:bun-load'])
  for (const m of ci.matchAll(/npm run ([a-z][\w:-]*)/g)) {
    const step = m[1]
    if (step === undefined || CI_ONLY_BY_DESIGN.has(step)) continue
    const validateStepNames = new Set(
      String(pkg.scripts?.validate ?? '')
        .split('&&')
        .map(
          (x) =>
            x
              .trim()
              .replace(/^npm run /, '')
              .split(/\s+/)[0],
        )
        .filter(Boolean),
    )
    const inValidate = validateStepNames.has(step)
    if (!inValidate) {
      problems.push(`.github/workflows/ci.yml runs "${step}" but \`validate\` does not`)
    }
  }
  // Plan 0448: the `bun-load` job is CI-only, so nothing that runs without Bun
  // would see it deleted, made conditional, or made non-blocking unless this
  // reads it. ADR-020 rule 3's "a static read of the CI workflow shows the jobs
  // always run".
  for (const p of checkBunLoadJob(ci)) problems.push(`bun-load CI job: ${p}`)
  // Plan 0509: CI runs this harness as shards plus a merge, and only the merge
  // checks the partition and the whole-set audits. A workflow that drops or
  // softens the merge leaves every shard green over an unchecked split.
  for (const p of checkNonvacuityJobs(ci)) problems.push(`nonvacuity CI jobs: ${p}`)
  // The shard and merge tests run only as the tail of `check:nonvacuity`; no other
  // runner picks them up. Dropping that tail would leave them running nowhere, in
  // silence (enforcement review of PR #250, I2).
  if (!String(pkg.scripts?.['check:nonvacuity'] ?? '').includes(SHARD_TESTS_LINK)) {
    problems.push(`check:nonvacuity no longer runs \`${SHARD_TESTS_LINK}\``)
  }
  const dupNames = duplicateNames(gates.map(([n]) => n))
  if (dupNames.length > 0) problems.push(`duplicate gate names: ${dupNames.join(', ')}`)
  // The guard's Bun breaks run only in that job, so a deleted break would read
  // as a smaller count there and nothing here. Pinned to the ids plan 0448 names.
  const BUN_BREAK_IDS = [
    'named-import-in-export',
    'named-import-in-bin',
    'on-import-entry-link-error',
    'excluded-package-loads',
    'other-bun-version',
    'fake-bun-runs-node',
    'package-dropped',
    'export-sets-exit-code',
    'entry-skipped',
    'package-filtered-after-read',
    'probe-hangs',
  ]
  const declaredBunBreaks = new Set(BUN_BREAKS.map((b) => b.id))
  for (const id of BUN_BREAK_IDS) {
    if (!declaredBunBreaks.has(id))
      problems.push(`check:bun-load's self-test no longer declares the break "${id}"`)
  }
  for (const c of checks) {
    if (NO_GATE_NEEDED[c] !== undefined) continue
    const g = GATE_FOR[c]
    if (g === undefined) problems.push(`${c} has no gate and no waiver`)
    else if (g.length === 0) problems.push(`${c} maps to an empty gate list`)
    else
      for (const one of g) {
        if (!names.has(one)) problems.push(`${c} maps to gate "${one}", which is not in the list`)
      }
  }
  // Every gate row must be claimed by some check:*, or the list has grown a row
  // nothing runs — the same silent drift one level over.
  const claimed = new Set(Object.values(GATE_FOR).flat())
  for (const [n] of gates) {
    if (typeof n === 'string' && !claimed.has(n) && !INSTRUMENTS.has(n)) {
      problems.push(`gate "${n}" is in the list but no check:* claims it`)
    }
  }
  // And the inverse of the row above, which had no check at all until bug 0247.
  //
  // `bad-waived-gates.mjs` answers for several gates by scenario name, selected
  // via argv. A scenario ADDED to that file without a matching `gates` row is
  // never run — and nothing said so. Measured: 0247's scenario shipped that way,
  // passed when invoked by hand, and `check:nonvacuity` reported the same 69
  // fixtures as before. It was noticed only because the number failed to move.
  //
  // Read from the SOURCE rather than by importing the fixture, which would run
  // its startup probe sweep as a side effect. Same technique as the
  // `corpus/*` rule-id sweep below, for the same reason: the declaration is the
  // thing to compare against, and a list maintained beside it can drift.
  const waivedGatesSource = readFileSync(
    join(repoRoot, 'scripts', 'nonvacuity', 'bad-waived-gates.mjs'),
    'utf8',
  )
  const declaredScenarios = [
    ...new Set([...waivedGatesSource.matchAll(/^SCENARIOS\['([^']+)'\]\s*=/gm)].map((m) => m[1])),
  ]
  if (declaredScenarios.length === 0) {
    problems.push(
      'bad-waived-gates.mjs declares no SCENARIOS this check could see — the pattern ' +
        'it scans for has drifted, so this check is asserting nothing',
    )
  }
  for (const scenario of declaredScenarios) {
    if (!names.has(scenario)) {
      problems.push(
        `bad-waived-gates.mjs declares scenario "${scenario}" but no gate row runs it — ` +
          `add one to \`gates\`, or the scenario is dead code that reads as coverage`,
      )
    }
  }

  const waived = Object.keys(NO_GATE_NEEDED).filter((k) => checks.includes(k)).length
  return {
    ok: problems.length === 0,
    status:
      problems.length === 0
        ? 'OK (every check:* accounted for, and every validate step runs in CI)'
        : // Named by what actually failed. The old text said "a check:* is
          // unaccounted for" unconditionally, which misdescribes the CI-drift
          // findings added in PR #72 — and a status line that names the wrong
          // fault sends the reader to the wrong file, which is the failure mode
          // bug 0174 is filed about.
          // Each problem is classed on its own, and the status names every class
          // present: one fallback label for everything not CI drift sent the
          // shard-test and CI-job findings to `GATE_FOR` (PR #250's review).
          `FAILED (${problems.length} problem(s): ${[...new Set(problems.map(coverageProblemClass))].join('; ')})`,
    detail:
      problems.length === 0
        ? `${checks.length} check:* scripts — ${Object.keys(GATE_FOR).length} gated by ` +
          `${Object.values(GATE_FOR).flat().length} fixtures, ${waived} waived`
        : problems.join(' · '),
  }
}

function coverageProblemClass(x) {
  if (x.startsWith('nonvacuity CI jobs:')) return 'the nonvacuity CI jobs'
  if (x.startsWith('bun-load CI job:')) return 'the bun-load CI job'
  if (x.startsWith('check:nonvacuity no longer runs')) return 'the shard tests are not wired'
  if (x.startsWith('duplicate gate names')) return 'duplicate gate names'
  if (x.startsWith("check:bun-load's self-test")) return 'a Bun break is no longer declared'
  if (x.startsWith('bad-waived-gates.mjs')) return 'a waived-gates scenario has no row'
  if (x.includes('ci.yml') || x.includes('CI path') || x.includes('in CI but not in'))
    return 'validate/CI drift'
  return 'a check:* is unaccounted for'
}

let allOk = true
// The self-check is the instrument, not a measurement: it does not "fail on
// violating input", it rejects a crashed fixture. Counting it among the gates
// would inflate the denominator — the exact over-claim this harness exists to
// prevent — so it carries its own status wording and is excluded from the count.
let gateCount = 0
const QA_ONLY = process.env.QA_ONLY ? process.env.QA_ONLY.split(',') : undefined

// Plan 0509: CI runs the fixtures as parallel shards and a merge job. With none
// of these set, the run below is the whole set, exactly as before.
const SHARD_SPEC = process.env[SHARD_ENV]
const MERGE_DIR = process.env[MERGE_ENV]
const planIdx = process.argv.indexOf('--plan')
const PLAN_TOTAL = planIdx === -1 ? undefined : process.argv[planIdx + 1]
const FIXTURE_NAMES = gates.map(([n]) => n).filter((n) => !INSTRUMENTS.has(n))
const modes = [SHARD_SPEC, MERGE_DIR, PLAN_TOTAL, QA_ONLY].filter((m) => m !== undefined)
if (modes.length > 1) {
  console.log(
    `nonvacuity: refusing to run — set at most one of ${SHARD_ENV}, ${MERGE_ENV}, --plan and QA_ONLY`,
  )
  process.exit(2)
}
// A duplicated name makes "every fixture in exactly one shard" unanswerable.
// `gateCoverage` reports it on an unsharded run; the shard and merge refuse it.
const DUPLICATE_NAMES = duplicateNames(gates.map(([n]) => n))

/**
 * The event loop turns once between two rows (finding 5155). Natively, what the engine holds for a
 * corpus or a handle this process loaded is given back by a finalizer once the object is collected,
 * and finalizers run only when the loop turns: a run that never yielded kept every corpus of every
 * in-process row to its end (3.8 GB, where this process peaks at 1.2 GB on eess's own build).
 */
const betweenRows = () => new Promise((resolve) => setImmediate(resolve))

const RAN = []
function runGate(name, run) {
  let res
  try {
    res = run()
  } catch (err) {
    res = { ok: false, detail: `harness error: ${err.message}` }
  }
  // Recorded here, after the fixture's `run()` returned or threw, so a shard's
  // `ran` is evidence that the fixture executed, not that the loop reached its
  // name (PR #250's enforcement re-review, V2/V3).
  RAN.push(name)
  if (!res.ok) allOk = false
  if (res.status === undefined) gateCount++
  const status =
    res.status ??
    (res.ok ? 'OK (fails on violating input)' : 'FAILED (did not fail on violating input)')
  console.log(`nonvacuity: ${name} — ${status} · ${res.detail}`)
  return res.ok
}

if (PLAN_TOTAL !== undefined) {
  // The assignment, without running anything: which shard a fixture lands in.
  const parsed = parseShard(`1/${PLAN_TOTAL}`)
  if ('error' in parsed) {
    console.log(`nonvacuity: --plan ${PLAN_TOTAL}: ${parsed.error}`)
    process.exit(2)
  }
  const shards = []
  for (let s = 1; s <= parsed.total; s++) {
    shards.push({ shard: s, selected: selectShard(FIXTURE_NAMES, s, parsed.total) })
  }
  console.log(
    JSON.stringify(
      { digest: digestOf(FIXTURE_NAMES), fixtures: FIXTURE_NAMES.length, shards },
      null,
      2,
    ),
  )
  process.exit(0)
}

if (SHARD_SPEC !== undefined) {
  const parsed = parseShard(SHARD_SPEC)
  if ('error' in parsed) {
    console.log(`nonvacuity: shard — FAILED · ${parsed.error}`)
    process.exit(1)
  }
  if (DUPLICATE_NAMES.length > 0) {
    console.log(`nonvacuity: shard — FAILED · duplicate gate names: ${DUPLICATE_NAMES.join(', ')}`)
    process.exit(1)
  }
  const { index, total } = parsed
  const selected = selectShard(FIXTURE_NAMES, index, total)
  const digest = digestOf(FIXTURE_NAMES)
  if (selected.length === 0) {
    // A shard that runs nothing would print a clean summary over zero fixtures.
    console.log(
      `nonvacuity: shard ${index}/${total} — FAILED · selected 0 of ${FIXTURE_NAMES.length} ` +
        'fixtures, so it proves nothing',
    )
    process.exit(1)
  }
  console.log(
    `nonvacuity: shard ${index}/${total} — ${selected.length} of ${FIXTURE_NAMES.length} ` +
      `fixtures (list ${digest})`,
  )
  const started = Date.now()
  const runs = new Map(gates)
  const failed = []
  const durations = {}
  // What actually ran: the names `runGate` recorded after each fixture's `run()`
  // returned. The selection is a declaration; this is the evidence (ADR-010), and
  // the shard and the merge both read it, never `selected`, for what ran (PR
  // #250's enforcement reviews, C1 and V2/V3). A mutant inside `runGate` that skips
  // `run()` and still records the name is not caught here; the unsharded harness
  // has always had the same exposure.
  for (const name of selected) {
    const t0 = Date.now()
    const built = mutantLibraryMs
    if (!runGate(name, runs.get(name))) failed.push(name)
    durations[name] = Date.now() - t0 - (mutantLibraryMs - built)
    await betweenRows()
  }
  if (!corpusInProcessAgreement()) allOk = false
  const ran = [...RAN]
  const durationMs = Date.now() - started
  const notRun = selected.filter((n) => !ran.includes(n))
  if (notRun.length > 0 || ran.length !== selected.length) {
    allOk = false
    console.log(
      `nonvacuity: shard ${index}/${total} — FAILED · selected ${selected.length} fixtures but ran ` +
        `${ran.length}; not run: ${notRun.join(', ') || '(a fixture ran twice)'}`,
    )
  }
  const reportPath = process.env[REPORT_ENV]
  if (reportPath !== undefined) {
    mkdirSync(dirname(reportPath), { recursive: true })
    writeFileSync(
      reportPath,
      JSON.stringify({
        shard: index,
        of: total,
        digest,
        selected,
        ran,
        failed,
        assertedRuleIds: [...ASSERTED_RULE_IDS].sort(),
        provenExamples: PROVEN_EXAMPLES,
        durationMs,
        mutantLibraryMs,
        durations,
      }) + '\n',
    )
  }
  console.log(
    allOk
      ? `\nnonvacuity: shard ${index}/${total} — ${ran.length} fixtures each fired on their ` +
          `violating input (${(durationMs / 1000).toFixed(1)}s). The whole-set checks — harness ` +
          'self-check, gate coverage, rule-id coverage and the shard partition — run in the merge.'
      : `\nnonvacuity: shard ${index}/${total} — FAILED: a fixture did not fire, or did not run — ` +
          'see above.',
  )
  process.exit(allOk ? 0 : 1)
}

let mergedRuleIds = ASSERTED_RULE_IDS
if (MERGE_DIR !== undefined) {
  // The whole-set half of a sharded run: the instruments, the partition, and
  // the rule-id audit over the union of what the shards asserted.
  for (const [name, run] of gates) if (INSTRUMENTS.has(name)) runGate(name, run)
  const reports = []
  for (const file of jsonFilesUnder(MERGE_DIR)) {
    let report
    try {
      report = JSON.parse(readFileSync(file, 'utf8'))
    } catch (err) {
      report = undefined
      console.log(`nonvacuity: shard partition — cannot read ${file}: ${err.message}`)
    }
    reports.push({ file, report })
  }
  const merged = mergeShardReports(FIXTURE_NAMES, reports)
  const problems = [
    ...(DUPLICATE_NAMES.length > 0 ? [`duplicate gate names: ${DUPLICATE_NAMES.join(', ')}`] : []),
    ...merged.problems,
  ]
  if (problems.length > 0) allOk = false
  console.log(
    problems.length === 0
      ? `nonvacuity: shard partition — OK · ${merged.fired} fixtures ran across ` +
          `${merged.shards} shards, each fixture in exactly one`
      : `nonvacuity: shard partition — FAILED · ${problems.join(' · ')}`,
  )
  const provenIn = reports.flatMap(({ report }) =>
    Array.isArray(report?.provenExamples) ? report.provenExamples : [],
  )
  if (!examplesEachProvenOnce(provenIn)) allOk = false
  // How even the split is, on every run: the durations were in the reports, read by nobody, while one
  // shard grew to its limit (bug 0552).
  console.log(
    `nonvacuity: shard times, set-up left out — ${shardTimes(reports.map((r) => r.report))}`,
  )
  // The count is what the shards ran and saw fire, never the length of the list.
  gateCount = problems.length === 0 ? merged.fired : 0
  mergedRuleIds = merged.assertedRuleIds
} else {
  for (const [name, run] of gates) {
    if (QA_ONLY && !QA_ONLY.includes(name)) continue
    runGate(name, run)
    await betweenRows()
  }
  if (!corpusInProcessAgreement()) allOk = false
  if (!QA_ONLY && !examplesEachProvenOnce(PROVEN_EXAMPLES)) allOk = false
}

/** Says whether the load-bearing rows proved every example of `examples/md/`, each in one of them. */
function examplesEachProvenOnce(proven) {
  const examples = exampleTests()
  const problems = unevenlyProven(examples, proven)
  console.log(
    problems.length === 0
      ? `nonvacuity: examples load-bearing — OK · ${examples.length} examples, each proven by one row`
      : `nonvacuity: examples load-bearing — FAILED · ${problems.join(' · ')}`,
  )
  return problems.length === 0
}

function jsonFilesUnder(dir) {
  let entries
  try {
    entries = readdirSync(dir, { withFileTypes: true })
  } catch {
    return []
  }
  return entries.flatMap((e) =>
    e.isDirectory()
      ? jsonFilesUnder(join(dir, e.name))
      : e.name.endsWith('.json')
        ? [join(dir, e.name)]
        : [],
  )
}

// ---- every rule id `check-corpus.mjs` can emit carries a fixture -----------
//
// `gateCoverage()` above asserts per-SCRIPT: every `check:*` has at least one
// fixture. That is not the same as every RULE having one, and the difference has
// bitten twice — three rule ids shipped behind a single fixture, and the manual
// "N of N are covered" audit that was supposed to catch it was done by hand with
// a regex that was wrong both times.
//
// Emitted ids are read from the SOURCE; asserted ids from the RUN. The two halves
// must come from different places or the audit proves nothing. The source is the
// gate and every module it imports, followed through theirs: `corpus/frozen-scope`
// is quoted only in `scripts/lib/frozen-scope.mjs`, which the gate imports, and an
// audit of the gate's own file could not see it (finding 6122).
const corpusSources = corpusRuleIdSources(repoRoot)
const corpusSource = corpusSources.map(({ text }) => text).join('\n')
const emittedRuleIds = corpusRuleIds(corpusSources)

// The extractor needs its OWN denominator. `[a-z-]+` — the obvious character
// class — cannot see `corpus/unfixtured-0218`, in a repo that names things 0218;
// review measured that id passing straight through. An instrument that looks for
// one shape and reports absence is the failure these gates exist to catch, so
// count the literal `ruleId:` assignments independently and refuse to pass when
// the two disagree.
const literalAssignments = (corpusSource.match(/\bruleId:\s*'/g) ?? []).length
const parsedAssignments = new Set(
  [...corpusSource.matchAll(/\bruleId:\s*'(corpus\/[a-z0-9-]+)'/g)].map((m) => m[1]),
).size
const unfixturedRuleIds = [...emittedRuleIds].filter((id) => !mergedRuleIds.has(id)).sort()

if (parsedAssignments < literalAssignments) {
  allOk = false
  console.log(
    `nonvacuity: rule-id coverage — FAILED · the extractor read ${parsedAssignments} of ` +
      `${literalAssignments} literal \`ruleId:\` assignments — an id it cannot parse is ` +
      'invisible to this audit, so the audit cannot honestly report absence',
  )
} else if (unfixturedRuleIds.length > 0) {
  allOk = false
  console.log(
    `nonvacuity: rule-id coverage — FAILED · check-corpus.mjs (with the ${corpusSources.length - 1} ` +
      `modules it imports) can emit ${unfixturedRuleIds.length} ` +
      `rule id(s) no fixture asserts on: ${unfixturedRuleIds.join(', ')}`,
  )
} else {
  console.log(
    `nonvacuity: rule-id coverage — OK · all ${emittedRuleIds.size} rule ids check-corpus.mjs ` +
      `(with the ${corpusSources.length - 1} modules it imports) can emit are asserted by a fixture`,
  )
}

// Bug 0127: "gates each failed" over-claimed — most fixtures prove their own
// condition fires, not that the production gate script invokes it. State
// what was actually measured.
// In merge mode no fixture runs here, so a failure is the merge's — a missing or
// stale report, the partition, an instrument, the rule-id audit — or a fixture a
// shard reported, which the partition line names. Blaming a fixture would send the
// reader to the wrong place (review of PR #250).
console.log(
  allOk
    ? `\nnonvacuity: ${gateCount} fixtures each fired on their violating input — no fixture is silently green.`
    : MERGE_DIR !== undefined
      ? '\nnonvacuity: the merge FAILED — see the FAILED lines above.'
      : '\nnonvacuity: at least one fixture did NOT fire on its violating input — see above.',
)
process.exit(allOk ? 0 : 1)
