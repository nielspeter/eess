# CLI

Run architecture rules without a test runner. The CLI wraps the same API you use in vitest/jest behind `npx @nielspeter/eess-ts` commands.

> Run it by the package's full name, `npx @nielspeter/eess-ts check …`: npx then runs the copy your project installed, and never looks for a package of another name. The command itself is `eess-ts`, so a script in `package.json` says `eess-ts check …`. The config file is read from `eess-ts.config.ts` (or `.js`) in your project root.

Most teams should put rules in test files and run them with vitest. The CLI is for teams that need standalone rule execution — pre-commit hooks, CI pipelines without a JS test runner, or one-off audits against unfamiliar codebases.

## Commands

### `check` — Run Rules

```bash
# Run rules from a file
npx @nielspeter/eess-ts check arch.rules.ts

# Multiple rule files
npx @nielspeter/eess-ts check layers.rules.ts naming.rules.ts body.rules.ts

# With baseline (only new violations fail)
npx @nielspeter/eess-ts check arch.rules.ts --baseline arch-baseline.json

# Diff-aware (only report violations in changed files)
npx @nielspeter/eess-ts check arch.rules.ts --changed --base main

# Watch mode — re-run on file changes
npx @nielspeter/eess-ts check arch.rules.ts --watch

# Output format
npx @nielspeter/eess-ts check arch.rules.ts --format github

# Autofix deterministic violations (dry-run preview)
npx @nielspeter/eess-ts check spec.rules.ts --fix

# Autofix and write the changes
npx @nielspeter/eess-ts check spec.rules.ts --fix --apply
```

#### How much each rule looked at

A rule whose glob has come to match one file, where it matched 200, passes in the same words. So a run ends with how much each rule looked at, the smallest part first:

```
✓ eess-ts — 3 rules across 1 file · 0 failing (0.4s)
  what each rule looked at:
    1 of 214 modules: `api/no-express`
    38 of 214 modules: `domain/no-infra`
    all 1290 functions: `no-eval`
```

It is no warning: a rule about one file looks at 1 of the files, and that is right. Read it against what the rule should match.

- **A run of more than eight rules names eight at most**, those that looked at the smallest part. Not among them are a rule that looked at everything, one that looked at nothing (it fails, or you declared that it may), and one that counts what is no part of a whole, as the pairs of a comparison. A name that several rules have is said once, where it looked at least: `` `no-express` ×7 `` are seven rules that looked at the same, and `(the least of 7)` says that the others looked at more.
- **Where every rule looked at everything** it is one line: `every rule looked at everything: all 214 modules`. Read the number. A `tsconfig.json` that has come to load 3 files of your project gives a green run too, and this is where you see it.
- **What is counted is said beside the number**: modules, documents, links, rows, scenarios, diagram classes. "Of how many" is all that the rule could select from, before `.that()`. For `rows()` it is every row of every table in the documents, so a table that has lost its heading is seen.
- **A rule that compares two sides says how many each holds**, by the label you gave it: `` `spec/adr-index` looked at ADR index row (28) and ADR file (28) ``. It says both where it asks one direction too, and there it is the only place where you see that the other side has fallen to one. That is so for `correspondence()`, `crossProject()`, `adrCitationsResolve()` and `diagramMatchesCode()`. In a run of more than eight rules look for `sides` in the JSON.
- **`(2 other rules do not say)`** counts the rules in the run that have no such number: those of a builder class that you wrote.
- **With hundreds of rules the lines cannot tell you which rule shrank.** Many rules are about one file or two, and one that fell from 200 to 2 stands behind them. No run knows what the last one looked at. Compare the report for a program before and after an upgrade, or a change of folders:

```bash
npx @nielspeter/eess-ts check arch.rules.ts --format json | jq -r '.rules[] | "\(.examined)\t\(.ruleId // .rule)"' | sort -k2 > now.txt
diff before.txt now.txt
```

In `--format json`, `rules` has an entry for each rule, after `violations`: `rule`, `ruleId`, `examined`, `unit` (what was counted), `of` where there is a whole, `sides` (`label` and `count` of each) for a rule that compares two, and `project`, the `tsconfig.json`. Under a test runner nothing is printed for a rule that passes: `rule.violations().examined` is the number to assert on.

#### `--fix` — deterministic autofix

`--fix` applies the repairs eess can prove are unique — a broken markdown link whose target moved to exactly one file, or a shortened `path:line` pointer that resolves to one file. It is **dry-run by default** (previews the edits, writes nothing); add `--apply` to write. Ambiguous cases, or anything requiring judgment (a missing section, a drifted spec), are never auto-applied — they are reported for a human or agent to resolve. This is the fix-side of the enforcement tiers: the deterministic layer repairs what it can prove, and routes the rest.

### `baseline` — Generate Baseline

```bash
# Generate baseline from current violations
npx @nielspeter/eess-ts baseline arch.rules.ts --output arch-baseline.json
```

Records all existing violations so that `check --baseline` only fails on new ones. A run in which something could not be judged exits 1, and leaves the file as it was where it would lose entries.

> **The baseline applies to findings the CLI collects.** A rule file that calls a
> terminal at module scope — `.check()` outside `export default [...]`, or a preset
> without `report: 'builders'` — prints its own findings before the CLI sees them,
> so `--baseline` does not filter those. `check` reports this rather than failing
> silently; the fix is the array-export form above, or `report: 'builders'` on the
> preset. See [Presets → `report`](./presets.md). See [Gradual Adoption](/core-concepts#baseline-mode) for details.

### `doctor` — Diagnose Rules

```bash
npx @nielspeter/eess-ts doctor arch.rules.ts
npx @nielspeter/eess-ts doctor arch.rules.ts --format json
```

Reports each rule that cannot enforce anything: a rule with no condition, a predicate written after
`.should()` that leaves nothing to check, a selector glob that matches no file, an exclusion that
names no rule, and a glob in `notImportFrom()` or `onlyHaveTypeImportsFrom()` that nothing meets.
It reads each rule's selection but does not evaluate its conditions, and exits 1 when it finds one.
It diagnoses rule files the CLI can load; a rule hosted in a vitest or jest file is diagnosed by
calling `diagnose()` from that file instead. It is not a build gate: `check` is.

A ban on a glob that nothing meets passes for good: `notImportFrom('src/infar/**')` beside a folder `src/infra`. `check` does not tell you; `doctor` does, with the name that is close and how to say that you mean it:

```
nothing meets "src/infar/**", so the rule forbids nothing by it: no file that the project reads, no import of it,
no installed package, and no file on disk under /work/shop. "src/infra" is there (src/infra): if it is meant, write
"src/infra/**". If it is right that nothing is there, not yet or no longer, declare it:
.expectMissing('src/infar/**', { not: 'src/infra' }).
```

What is [declared missing](/modules#a-folder-that-is-not-there-yet-or-no-longer) is not reported, a glob or a layer. At the end `doctor` counts what keeps the other globs alive, and lists each that only a file on disk meets, one that the project does not read. That may be what a build left behind on your machine:

```
Globs that the rules forbid an import by: 9 (6 met by a file that the project reads, 1 met by a package, 1 met by the disk alone, 1 not asked).
  Met by the disk alone, which another checkout may not have:
    src/old/** (layers/no-old): src/old/cache/x.json
```

It lists too each glob that names [a package by its folder](/modules#a-package-by-its-folder), `'**/node_modules/knex/**'`, where the package is not installed. No import of it is found by that until it is, and `'knex/**'` finds one today. In the document the entry has that as `write`.

In `--format json` each glob is an entry in `targets`: `rule`, `glob`, `ground` (`project`, `import`, `disk`, `package`, `declared`, `not-asked`, `not-determined` or `none`), and `at`, the file or the reason. A ban on a package is never reported, installed or not: it finds the package on the day that it comes. There is one exception, a package of your own workspace by its folder: `'**/node_modules/@acme/core/**'` finds nothing, for an import of it leads to its source, and `doctor` says to write `'@acme/core/**'`. So a glob is not asked where it is one name (`knex`, `eslint-*`), nor where no folder has the name that it begins with (`@vendor/**`, `moment/locale/**`). Nor is one that begins with `..`, or one that names a folder that eess does not look into (`**/dist/**`).

A rule may write a module in each of its endings, `'**/db.js', '**/db.ts'`, as braces do: that is reported only where no file is there for any of them. And where the rule has the glob already that `doctor` would offer, it says that this one can go.

### `explain` — Dump Rule Metadata

```bash
# JSON output (default)
npx @nielspeter/eess-ts explain arch.rules.ts

# Markdown table
npx @nielspeter/eess-ts explain arch.rules.ts --markdown

# Agent prompt block — sentinel-wrapped, for pasting into an agent's context
npx @nielspeter/eess-ts explain arch.rules.ts --format agent
```

Outputs a structured description of every rule — id, description, because, suggestion, and what it [declares missing](/modules#a-folder-that-is-not-there-yet-or-no-longer) — without executing them. `--format agent` emits an imperative, sentinel-wrapped block an agent can consume directly. See [Explain Command](/explain) for use cases.

## Options

| Flag                | Short | Description                                                                                           |
| ------------------- | ----- | ----------------------------------------------------------------------------------------------------- |
| `--baseline <path>` |       | Baseline file for filtering known violations                                                          |
| `--output <path>`   |       | Output path for baseline file (default: `arch-baseline.json`)                                         |
| `--changed`         |       | Only report violations in files changed since base branch                                             |
| `--base <branch>`   |       | Base branch for `--changed` (default: `main`)                                                         |
| `--format <format>` |       | Output format: `terminal`, `json`, `github`, `auto` (default: `auto`); `explain` also accepts `agent` |
| `--fix`             |       | Show deterministic autofixes for unique repairs (dry run)                                             |
| `--apply`           |       | Write the fixes surfaced by `--fix`                                                                   |
| `--watch`           | `-w`  | Watch for file changes and re-run (check command only)                                                |
| `--config <path>`   |       | Path to config file                                                                                   |
| `--version`         | `-v`  | Show version number                                                                                   |
| `--help`            | `-h`  | Show help message                                                                                     |

## Config File

Optional `eess-ts.config.ts` in your project root:

```typescript
import { defineConfig } from '@nielspeter/eess-ts'

export default defineConfig({
  project: 'tsconfig.json',
  rules: ['arch.rules.ts'],
  baseline: 'arch-baseline.json',
  format: 'auto',
  watchDirs: ['src'], // directories to watch in --watch mode
})
```

CLI flags override config file values. Config file overrides defaults.

## Rule Files

A rule file exports an array of rule builders:

```typescript
// arch.rules.ts
import { project, classes, modules, call } from '@nielspeter/eess-ts'

const p = project('tsconfig.json')

export default [
  classes(p).that().extend('BaseRepository').should().notContain(call('parseInt')),
  modules(p).that().resideInFolder('src/domain/**').should().notImportFrom('src/repositories/**'),
]
```

The CLI calls `.check()` on each builder. Rule files use the same API as test files.

## Watch Mode

`--watch` re-runs all rules when source files change:

```bash
npx @nielspeter/eess-ts check arch.rules.ts --watch
```

- Watches `src/` by default (configurable via `watchDirs` in config)
- Also watches the rule files themselves
- Debounces rapid saves (250ms window)
- Clears screen between runs, preserving scrollback
- Only triggers on changes of TypeScript and JavaScript files (`.ts`, `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`)
- Queues a re-run if a change arrives during a check, the first one included
- Runs without end where a rule file, or a tool it starts, writes a watched file on every run: each run
  is then the next one's change. Write the file only when its text differs, or outside `watchDirs`
- Ends at once, exit 1, where no native library loads, printing the refusal as `check` does: no edit
  brings the library. A rule the engine refuses is reported in the run, and the watch goes on

### Large projects

Every run, watch or not, reloads the project: eess's native engine parses every file the tsconfig includes, and the first rule that reads a type (a type condition such as `haveReturnTypeMatching()`, or your own function calling `getType()`) builds TypeScript's checker on top of that. Those two stages are the cost, and they scale with the files you hand the rules, not with the rules you write. A suite of rules that reads no type never pays the second stage; import and dependency rules are resolved by the engine without it.

`--changed` does not reduce either stage. It filters the report to files touched since the base branch; evaluation stays whole-project, because cross-file rules need the graph.

The lever that does reduce the cost is the project itself: a narrower `tsconfig.json`, or one `project()` per rule file so each file loads only what its rules need. Its cost is stated in the same breath: cross-file conditions — `beImported()`, `haveNoUnusedExports()`, `beFreeOfCycles()`, layer rules — only see what was loaded, so a module imported only from outside the narrowed project reads as dead. Keep the whole graph for the rules that need it, and narrow for the rest. Splitting rules into test files under `vitest --watch` is the same trade with the runner's file watching in place of `--watch`.

**Linux users:** `fs.watch` with recursive watching may need a higher inotify limit:

```bash
sudo sysctl fs.inotify.max_user_watches=524288
```

## CI Integration

Architecture rules are tests. If your CI already runs `npm test`, it already runs architecture rules.

For standalone CI steps:

```yaml
# .github/workflows/ci.yml
- run: npx @nielspeter/eess-ts check arch.rules.ts --format github
```

The `--format github` flag emits violations as GitHub Actions annotations — they appear inline on PR diffs. Each annotation names its file from the repository's folder, which a GitHub Actions run gives as `GITHUB_WORKSPACE`, so a project in a subfolder of its repository can be checked from its own folder. Where that variable is not set, or does not hold the file, the path is from the folder the command runs in.

Use `--format auto` (the default) to auto-detect the environment.
