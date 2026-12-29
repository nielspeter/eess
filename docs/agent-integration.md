# Agent integration recipes

eess's output is designed to be consumed **inside the agent loop** — every
violation carries the rule id, the rationale (`because`), a `Fix:` suggestion,
and `file:line`, in terminal, `--format json`, or `--format github` form. These
three recipes wire that signal into the places agents actually meet it. Each
snippet was executed against a real project before being written down.

_Prerequisite for all three: Node >= 24, on a platform eess's native library ships for
([The native library](./getting-started.md#the-native-library)). eess itself is ESM-only
([ADR-004](../adr/004-esm-only-package.md)), but your project doesn't have to
be — the CLI loads your config and rule files via jiti, so `"type":
"commonjs"` projects work as-is ([bug 0074](../work/bugs/fixed/0074-init-esm-type-module.md))._

## 1. CI gate — GitHub Actions

Violations render as inline PR annotations via `--format github`
(`::error file=…,line=…` — shown on the exact offending lines in the diff
view):

```yaml
name: arch
on:
  pull_request:
    branches: [main]
jobs:
  arch:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v6
      - uses: actions/setup-node@v6
        with:
          node-version: 24
          cache: npm
      - run: npm ci
      - run: npx @nielspeter/eess-ts check arch.rules.ts --format github
```

That's the whole job for a normal consumer project: `@nielspeter/eess-ts`
ships prebuilt, so `npm ci` links the `eess-ts` bin directly.

**Monorepo caveat** (only if eess-ts is a _workspace package built from
source_, as in this repo): `npm ci` cannot link a workspace bin whose build
output doesn't exist yet at install time. Build first, then `npm rebuild` to
re-link the bins — this repo's own [`ci.yml`](../.github/workflows/ci.yml)
shows the working order.

## 2. In-loop gate — Claude Code hook

CI feedback arrives after the agent has moved on. A [Claude Code
hook](https://docs.anthropic.com/en/docs/claude-code/hooks) runs the gate
_while the agent works_, so a violation reaches it with `because`/`Fix:` in
the same session that introduced it. In `.claude/settings.json`:

```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "npx @nielspeter/eess-ts check arch.rules.ts --changed 2>&1 | tail -40"
          }
        ]
      }
    ]
  }
}
```

`--changed` filters the **report** to files touched on the current branch
(`--base main` to change the comparison branch). Every rule still evaluates
the whole project — cross-file rules need the graph, and the kernel's own
docstring says so (`packages/core/src/diff-aware.ts:9`) — so the run costs
the same as without the flag. What it buys the hook is a report scoped to the
agent's own edits, not a faster run; for what does make a run cheaper on a
large repository, see the large-projects note in the [CLI guide](./cli.md).
A non-empty result lands in the agent's context as feedback; the agent fixes
the violation using the `Fix:` line instead of waiting to fail in CI. In this
repo the equivalent fast loop is `npm run check:fast` (integrity + release +
corpus + spec + arch + family, skipping build and tests).

## 3. Standing instructions — the AGENTS.md sentinel block

`explain --format agent` renders the _actual rules_ as an imperative block
("Do NOT …"), wrapped in sentinel markers, with a check-in-your-loop preamble.
Regenerating it whenever rules change means the agent's standing instructions
**cannot drift from what CI enforces** — eess's own drift-prevention applied
to the prompt layer.

**The line to look for once you enable `agentGuardrails`'s
`noVerdictOutsideRules`** (see [presets](./presets.md#agentguardrails)) is its
imperative — "Do NOT import eess as a value … outside a rule file … and inside
one, reach the verdict through a builder, never a hand-written loop". That is
the "do not hand-roll a gate" instruction, and it is the one this whole layer
exists to deliver: the rule reaches the agent **before** it writes the wrong
thing, rather than reddening afterwards. The remedy deliberately leads with the
construction that reaches the evidence floor and not with "move it into a rules
file" — the same loop moved there is inside the exemption and green, so that
advice would un-detect the problem instead of fixing it.

```bash
#!/usr/bin/env bash
# update-agents-block.sh — regenerate the eess block in AGENTS.md (idempotent)
set -euo pipefail

npx @nielspeter/eess-ts explain arch.rules.ts --format agent > /tmp/eess-agent-block.md
# Guard: a failed/empty explain must never wipe the existing block.
[ -s /tmp/eess-agent-block.md ] || { echo "explain produced no output — AGENTS.md untouched" >&2; exit 1; }

if grep -q 'eess-ts:start' AGENTS.md 2>/dev/null; then
  # Replace everything between the sentinels with the fresh block.
  awk '/<!-- eess-ts:start -->/{while((getline l < "/tmp/eess-agent-block.md")>0) print l; skip=1; next}
       /<!-- eess-ts:end -->/{skip=0; next}
       skip{next} {print}' AGENTS.md > AGENTS.md.tmp && mv AGENTS.md.tmp AGENTS.md
else
  printf '\n' >> AGENTS.md
  cat /tmp/eess-agent-block.md >> AGENTS.md
fi
```

First run appends the block after your existing content; every later run
replaces only what's between `<!-- eess-ts:start -->` and
`<!-- eess-ts:end -->`. Verified idempotent: running it twice yields one
sentinel pair and identical content, with the surrounding file untouched. Run
it from a git hook, from CI (fail if `git diff` is non-empty afterwards — the
committed block drifted from the rules), or just whenever `arch.rules.ts`
changes.

---

The three compose into one loop: the **sentinel block** tells the agent the
rules before it writes, the **hook** corrects it while it works, and **CI**
is the backstop that makes the rules non-negotiable. Same rules, three
delivery points, zero drift between them.

A fourth loop **authors** the rules in the first place: the
[`eess-adr-author` / `eess-adr-validate` skills](../skills/README.md) turn an ADR
clause into an enforceable rule and check the translation is faithful. In this
repo they run as an enforced workflow —
[`.claude/workflows/adr-enforce.mjs`](../.claude/workflows/adr-enforce.mjs) — with
the author and validator as separate agents on different models, so an agent can't
bless its own rule.
