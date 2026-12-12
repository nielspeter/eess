# eess

**Architecture guardrails for AI coding agents.** _Deterministic gates that
ground the agent loop — drift fails the build._

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT)
[![Node.js >= 24](https://img.shields.io/badge/node-%3E%3D24-brightgreen)](https://nodejs.org/)

> **New in 1.0: a native engine judges every rule.** The same rules give the same findings, in a
> fraction of the time: eess's own architecture check runs in 2.3 s instead of 17.9 s, and 245 rules
> over zod in 10 s instead of 221 s. Upgrading from 0.22? Start with
> [Migrating to 1.0](./docs/migrating-to-1.0.md); the numbers and platforms are
> [below](#native-in-10).

AI agents ship code that compiles, passes review at a glance, and quietly
violates the decisions your team spent months establishing — generic errors
instead of your typed ones, inline logic instead of the shared helper, an
import that breaches a layer boundary, a stub that looks finished. A rule in
the prompt is a suggestion; a rule in code cannot be escaped. eess turns your
architecture into rules that run in CI and in the agent's own loop, with
violations written for the agent to fix: what's wrong, **why** it matters, and
**how** to fix it.

## Sixty seconds to an enforced floor

```bash
npm install -D @nielspeter/eess-ts
npx eess-ts init          # scaffolds arch.rules.ts (editable guardrails), config, npm scripts
npx eess-ts check         # runs them — violations carry because / Fix / file:line
```

Then hand the rules to your agent — `explain --format agent` emits an
imperative, sentinel-wrapped block for `AGENTS.md` / `CLAUDE.md`, regenerated
from the actual rules so the agent's instructions can never drift from what CI
enforces:

```bash
npx eess-ts explain arch.rules.ts --format agent >> AGENTS.md
```

When the agent violates a rule anyway, `eess-ts check --format json` gives it
the violation, the rationale, and the suggested fix — in its edit loop, not in
next week's review. See the [agent integration recipes](./docs/agent-integration.md)
for CI, Claude Code hooks, and the AGENTS.md workflow, and the
[`eess-ts` guide](./packages/ts/README.md) for the full DSL (imports, layers,
function bodies, types, metrics, smells).

## Native in 1.0

From 1.0, eess's native engine judges every rule. You still write the rules in TypeScript, whether
they check TypeScript, Markdown, Mermaid diagrams or Gherkin features. The same rules give the same
findings (bar the few fixes below), in a fraction of the time and memory:

| run, against 0.22                                       | 0.22             | 1.0             |
| ------------------------------------------------------- | ---------------- | --------------- |
| `check:arch`, eess's own architecture rules             | 17.9 s, 1054 MB  | 2.3 s, 644 MB   |
| eess's 19 gates, one after another                      | 79.0 s           | 34.2 s          |
| 245 rules over [zod](https://github.com/colinhacks/zod) | 220.7 s, 3709 MB | 10.3 s, 2580 MB |
| 245 rules over [hono](https://github.com/honojs/hono)   | 40.0 s, 1723 MB  | 2.3 s, 605 MB   |
| 245 rules over [ky](https://github.com/sindresorhus/ky) | 4.9 s, 600 MB    | 1.0 s, 334 MB   |

Medians of 5 runs after a warm-up, 0.22 (commit `8595143`) and 1.0 taken in turn, on a 12-thread
Linux machine at low load; memory is the peak of the largest process. eess-ts's
[Performance](./packages/ts/README.md#performance) note says what ran over zod, hono and ky, and
[`scripts/bench`](./scripts/bench/README.md) reruns it.

The engine is a compiled library, installed for you as an optional dependency, for Linux on x64 and
arm64 (glibc) and macOS on arm64. Anywhere else, Alpine and other musl Linux included, every rule
fails with `no-binary-for-this-platform` rather than pass unjudged
([`@nielspeter/eess-binding`](./packages/binding/README.md)).

**Upgrading from 0.22?** All six packages move to 1.0.0 together. Deprecated aliases and legacy
names are removed, and a few findings change on purpose, where 0.22 answered wrongly or decided
something only you can decide. [Migrating to 1.0](./docs/migrating-to-1.0.md) covers all of it;
[Migrating to 0.22](./docs/migrating-to-0.22.md) and the pages before it cover older releases.

## It grows into a family

The guardrails are the front door. Behind it, eess is a **compiler for
specs**: markdown ADRs, Mermaid diagrams, Gherkin features, and architecture
rules validated against the code — and against each other — so drift in either
direction fails the build. New here? [What is eess?](./docs/what-is-eess.md) is
a five-minute intro; the [manifesto](./docs/manifesto.md) is the full design;
the [worked example](./docs/eess-walkthrough-calculator.md) builds it up step
by step.

Artifacts are **siblings, not hierarchical**: TypeScript, Mermaid diagrams, and
Markdown specs all sit on equal footing, validated by one shared kernel. This
monorepo is built the same way — a dialect-independent kernel with dialects as
sibling packages around it.

## Packages

| Package                                                      | What it validates                                                        | Status |
| ------------------------------------------------------------ | ------------------------------------------------------------------------ | ------ |
| [`@nielspeter/eess`](./packages/core)                        | The kernel — rule engine, no dialect knowledge                           | 0.12.x |
| [`@nielspeter/eess-ts`](./packages/ts)                       | TypeScript source (imports, bodies, layers, types)                       | 0.16.x |
| [`@nielspeter/eess-mermaid`](./packages/mermaid)             | Mermaid class diagrams                                                   | 0.10.x |
| [`@nielspeter/eess-md`](./packages/md)                       | Markdown corpus — links, code pointers, ADR tables                       | 0.19.x |
| [`@nielspeter/eess-gherkin`](./packages/gherkin)             | Gherkin features — scenarios as citable elements                         | 0.9.x  |
| [`@nielspeter/eess-crossvalidate`](./packages/crossvalidate) | Cross-validation — diagram↔code, ADR↔test, story↔scenario, scenario↔test | 0.14.x |
| [`@nielspeter/eess-binding`](./packages/binding)             | The native engine's Node library, which every package judges through     | 0.1.x  |

Each dialect builds its rules on the kernel and is judged by its own engine in eess's native library, which parses its files (eess-ts asks TypeScript's own checker for types); the kernel loads the library through `@nielspeter/eess-binding`. The Markdown dialect ([plan 0058](./work/plans/completed/0058-markdown-dialect-eess-md.md)) and cross-validation between dialects ([plan 0059](./work/plans/completed/0059-cross-validation-eess-crossvalidate.md)) are sibling packages on the same kernel — new dialects land without restructuring.

## eess validates eess

Green checkmarks are gameable — agents are measurably good at making a test
pass without solving the problem. eess's answer is that every gate must
**prove it can fail**: this repository is customer zero, every dialect
enforces on the repo that builds it, in CI, with no baselines and no silenced
rules —

- `check:arch` — eess-ts validates the monorepo's own architecture: kernel purity, dialect isolation, and an internal policy (layering, cycles, security, hygiene, metrics, the ADR-005 `as`/`!` bans) over every package ([arch.rules.ts](./arch.rules.ts), [arch.internal.rules.ts](./arch.internal.rules.ts))
- `check:family` — eess-ts validates that each sibling dialect re-exports every kernel symbol its own source imports, so installing one dialect never requires a second, direct `@nielspeter/eess` install ([family.rules.ts](./family.rules.ts))
- `check:diagram` — eess-mermaid validates [docs/architecture.mmd](./docs/architecture.mmd), the kernel's class diagram
- `check:crossval` — eess-crossvalidate keeps that diagram and the kernel's code in agreement (both directions), resolves every test an ADR cites against the real AST, and binds each Gherkin scenario to the test that proves it (both directions) — a renamed or uncited scenario fails the build
- `check:corpus` — eess-md validates 100 markdown docs: cross-links, live `path:line` code pointers, and the tiered `## Enforcement` table in every [ADR](./adr)
- `check:spec` — eess-md + `correspondence()` bind markdown _specs_ to code: this Packages table stays in sync with the workspace, and the [CLAUDE.md](./CLAUDE.md) ADR index stays in sync with [`adr/`](./adr) — drift either way fails the build ([spec.rules.ts](./spec.rules.ts))
- `check:nonvacuity` — every gate above is proven to fail on committed violating fixtures: no green-but-empty gates

The full audit surface — every adopted rule, every exclusion with its written reason — is [work/dogfood-coverage.md](./work/dogfood-coverage.md).

## AI integration layer

The deterministic gates prove a rule _exists_ and the code _satisfies_ it — not that the rule _means_ what the ADR clause says. That last check is a judgment (Tier 4), so it's done by an agent. [`skills/`](./skills) ships two Claude Code skills for the loop: **`eess-adr-author`** (translate a decision into an enforceable rule + an honest Enforcement row) and **`eess-adr-validate`** (adversarially audit that the rule faithfully enforces the clause). See [skills/README.md](./skills/README.md).

This repo wires those two halves into an **enforced** loop: [`.claude/workflows/adr-enforce.mjs`](./.claude/workflows/adr-enforce.mjs) runs the author and the validator as **separate agents on different models** (a gate can't mark its own homework), with a bounded fix loop that escalates to a human for the Tier-5 ratify — never auto-`gated`.

## Development

npm workspaces. Build order is native library → kernel → dialects (`npm run build` builds the library with Cargo first, so it needs the Rust toolchain pinned in `native/rust-toolchain.toml`; a dialect typechecks against the kernel's built declarations).

```bash
npm install
npm run build        # all packages, in dependency order
npm run test         # all workspaces
npm run typecheck
npm run lint
```

Releases use [changesets](https://github.com/changesets/changesets) with independent per-package versioning (`npm run changeset` to record a change, `npm run version-packages` to apply bumps).

## License

MIT
