# Bug 1125: the CLI page names only a `.ts` rule file, which Node warns of in a package that is no module

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 (from npm, Node 24.22), on an invented project; `docs/cli.md` read as it stands on `eess-py-next`.
- **Severity:** Low. Documentation. The rule file is loaded and judged, and the verdict is right. Every run begins with a warning of Node's that tells the author to change their package, which an application should not do for a rule file.
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project
- **Reported:** 2026-12-28

## Symptom

`docs/cli.md` writes every command with `arch.rules.ts` (fifteen lines of the page hold the name, thirteen of them a command, the first at `docs/cli.md:15`). In a package whose
`package.json` has no `"type"`, which is how a Next.js application is made:

```
(node:…) [MODULE_TYPELESS_PACKAGE_JSON] Warning: Module type of file:///…/core.rules.ts is not specified and it doesn't parse as CommonJS.
Reparsing as ES module because module syntax was detected. This incurs a performance overhead.
To eliminate this warning, add "type": "module" to /…/package.json.

✓ eess-ts — 1 rule across 1 file · 0 failing
```

And where it says `"type": "commonjs"`, as `npm init` writes today:

```
(node:…) Warning: Failed to load the ES module: /…/core.rules.ts. Make sure to set "type": "module" in the nearest package.json file or use the .mjs extension.

✓ eess-ts — 1 rule across 1 file · 0 failing
```

The same file named `core.rules.mts` runs with neither. No page says so.

## Reproduction

In a new, empty folder:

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
cat > core.rules.ts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
export default [modules(p).that().resideInFolder('src/core/**').should().notImportFrom('src/components/**').rule({ id: 'core/below', because: 'x' })]
EOF
npx eess-ts check core.rules.ts        # Node's warning, then the summary
cp core.rules.ts core.rules.mts && npx eess-ts check core.rules.mts        # the summary alone
```

## Root cause

As designed, and the page did not follow. [ADR-015](../../adr/015-the-kernel-extends-resolution-never-execution.md)
decides that "a consumer's file is executed by Node, not handed to a transpiler", and keeps the other loader for one
case, "a consumer project that is `"type": "commonjs"` while the file uses ESM syntax". So a `.ts` rule file is what
Node makes of it in that package, and the warnings are Node's own, of that. The file is judged either way. What Node
needs to know is in the extension: `.mts` is a module wherever it lies.

## Fix

Not written. `docs/cli.md` says, where it first names a rule file: in a package that is not `"type": "module"`, name it
`arch.rules.mts`; do not change the package for it.

## Verification

- [ ] `docs/cli.md` names `.mts` for a package that is no module, and why.

Deferred: none
