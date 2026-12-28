# Bug 1124: a stale exclusion never fails a rule, even one that declares all excluded

## Status

- **State:** Draft, and waiting for the owner's answer before it can be Ready. Reproduced on `@nielspeter/eess-ts` 1.0.7 (from npm, Node 24) and on eess-py 1.0.0 (`eess` 1.0.6, from PyPI, Python 3.13), on invented projects; the cause read at the release's sources. **What it should be is the owner's to say** (below); this record holds the measurement and the question.
- **Severity:** Medium. An honesty gap, and the road to a false green: an exclusion that excuses nothing is told on stderr and the run exits 0, so a list of excused files "that only shrinks" is held by nobody. The entry then excuses the next finding of that name in silence. The owner's words of 2026-12-28, of the same weakness in a waiver comment: "a 'warning' can and will be ignored by a ai agent".
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project, and the Python trial of the same day, which measured the same in eess-py
- **Reported:** 2026-12-28
- **Scope:** the kernel's filter, so every dialect and both hosts.

## Symptom

A rule with an exclusion that matches no finding. In eess-ts, with and without `.expectAllExcluded()`:

```
[eess] Unused exclusion 'Gone.tsx' in rule 'stale/plain'. It matched zero violations — it may be stale after a rename.
[eess] Unused exclusion 'Gone.tsx' in rule 'stale/all-excluded'. It matched zero violations — it may be stale after a rename.

✓ eess-ts — 2 rules across 1 file · 0 failing
```

Exit 0. In eess-py, a rule that excludes one module that does break it and one that is not there, with
`.expect_all_excluded()`:

```
[eess] Unused exclusion 'depot.gone' in rule 'shop/no-database'. It matched zero violations — it may be stale after a rename. Remove it, or correct it.
✓ eess — 1 rule across 1 file · 0 failing
```

Exit 0. Under `rule.violations()` in Python the same is an `ArchWarning`.

`.expectAllExcluded()` reads as the declaration that the list is exact. It is not: it says only that the exclusions may
take every finding. Nothing an author can write makes a spent entry fail.

## Reproduction

In a new, empty folder, both hosts:

```bash
mkdir -p 'src/app/(staff)/rota' 'src/app/(shop)/home' src/core/http/generated src/components
printf '{ "name": "web", "private": true, "version": "0.1.0" }\n' > package.json
cat > tsconfig.json <<'EOF'
{
  "compilerOptions": {
    "target": "ES2017", "lib": ["dom", "dom.iterable", "esnext"], "allowJs": true, "skipLibCheck": true, "strict": true,
    "noEmit": true, "esModuleInterop": true, "module": "esnext", "moduleResolution": "bundler", "resolveJsonModule": true,
    "isolatedModules": true, "jsx": "preserve", "incremental": true, "paths": { "@/*": ["./src/*"] }
  },
  "include": ["**/*.ts", "**/*.tsx"],
  "exclude": ["node_modules"]
}
EOF
printf 'export default function StaffLayout({ children }: { children: unknown }) { return children }\n' > 'src/app/(staff)/layout.tsx'
printf 'export default function Rota() { return null }\n' > 'src/app/(staff)/rota/page.tsx'
printf 'export default function ShopLayout({ children }: { children: unknown }) { return children }\n' > 'src/app/(shop)/layout.tsx'
printf 'import StaffLayout from "@/app/(staff)/layout"\nexport default function Home() { return StaffLayout({ children: null }) }\n' > 'src/app/(shop)/home/page.tsx'
printf 'export const address = process.env.API_URL\n' > src/core/http/backend.ts
printf 'export type Order = { id: string }\nexport const orderSchema = { parse: (x: unknown) => x as Order }\n' > src/core/http/generated/client.ts
printf '"use client"\nimport { orderSchema, type Order } from "@/core/http/generated/client"\nexport function OrderForm(): Order { return orderSchema.parse({}) }\n' > src/components/OrderForm.tsx
npm install --silent --no-audit --no-fund @nielspeter/eess-ts@1.0.7 typescript@5
cat > stale.rules.mts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
export default [
  modules(p).that().resideInFolder('src/components/**').should().notImportFrom('src/core/http/backend.ts').excluding('Gone.tsx').rule({ id: 'stale/plain', because: 'x' }),
  modules(p).that().resideInFolder('src/components/**').should().onlyHaveTypeImportsFrom('src/core/http/generated/**').excluding('OrderForm.tsx', 'Gone.tsx').expectAllExcluded().rule({ id: 'stale/all-excluded', because: 'x' }),
]
EOF
npx eess-ts check stale.rules.mts; echo "exit $?"
uv venv -q --python 3.13 && uv pip install -q --link-mode=copy --no-cache eess-py==1.0.0
mkdir -p depot/shop && : > depot/__init__.py && : > depot/shop/__init__.py && printf 'import sqlite3\n' > depot/shop/home.py
cat > stale_rules.py <<'EOF'
from eess_py import modules, modules_named, project

p = project(".")
RULES = [
    modules(p).that().reside_in("depot/shop/**").should().not_import(modules_named("sqlite3"))
    .excluding("depot.shop.home", "depot.gone").expect_all_excluded().rule(id="shop/no-database", because="x"),
]
EOF
.venv/bin/eess check stale_rules.py --format terminal; echo "exit $?"
```

## Root cause

The kernel's filter writes the unused exclusion to stderr and goes on
(`native/crates/eess-kernel-native/src/filters.rs:627`); `expect_all_excluded` is read in one place, to let a rule pass
whose every finding was excluded (`native/crates/eess-kernel-native/src/filters.rs:598`).

**It is [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)'s first rule, not
built.** Its clause 1: "An exclusion is resolved against the rule's own violations. One that matches none is a
configuration finding (it is stale; the ratchet has closed and the exclusion must go)." That ADR is Proposed since
2026-10-05, "not ready to rule", and "nothing below binds"; it "is rewritten after the maintainer decides how
exclusions should work". So this is not a defect against a binding decision. It is the decision that ADR is waiting
for, met by an adopter.

**The comment half of that rule was decided on 2026-12-28.** A decision record that is not yet on this branch (numbered
028, Proposed, on the branch `warn-a-waiver-that-waives-nothing`, being reworked; it is linked here when it lands) takes
up a waiver comment that waives nothing, and says of itself that it decides "the comment half of rule 1" of that same
ADR, "which never bound". The owner's direction for it is that such a thing is an error, in the words quoted above.
**Whether a stale `.excluding()` is an error too is the owner's question, asked with that record.**

**It has been weighed once, and not ruled.** The review of that ADR's research
([spike 0386](../spikes/0386-strings-that-name-code.md), "Review") objected to exactly this half: an exclusion that
matches nothing was "remedy-optional and never a fault" by a recorded decision, `silent()` exists for exclusion lists
shared across workspaces, and "an unsuppressable stale finding with `silent()` exempting nothing removes that public
API and gives the shared-list recipe no achievable remedy"; this repository has the shape too, two lists shared by two
rules each. [Spike 1092](../spikes/1092-what-a-waiver-left-over-a-clean-line-excuses-and-what-saying-so-costs.md),
which prepared the waiver comment's decision, measured the same note and exit 0 for `.excluding()` in eess-py, eess-ts
and eess-md, said that the objection "is about patterns in a rule file" and not about a comment, and left
`.excluding()` to that review's ruling. So an answer has to say what a list shared by several rules does, and what
`silent()` is for afterwards. The two are one weakness: a sanction that is spent, said where an agent does not read.

## Fix

Not designed here, and this record is not Ready until the owner has answered: it waits for that, not for a test. If an error: an exclusion that matches no finding fails its rule,
unsuppressably, in every dialect and host, and a release says so as a break
([bug 0789](./fixed/0789-eess-py-fails-a-rule-for-an-unused-exclusion.md) is the record of eess-py doing so once and
being brought back to the family's note). If it stays a note: `.expectAllExcluded()`, or a declaration beside it, is
the author's way to ask for it.

## Verification

- [ ] Red test written first, by the owner's answer (which this record waits for before it is Ready, with a link to the waiver comment's decision record), through `eess-ts check` and `eess check`: the runs above.
- [ ] A list of exclusions shared by two rules, and one marked `silent()`, each do what the answer says.

Deferred: none
