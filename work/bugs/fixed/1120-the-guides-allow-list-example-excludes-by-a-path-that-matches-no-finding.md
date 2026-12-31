# Bug 1120: the guide's allow-list example excludes by a path that matches no finding

## Status

- **State:** Fixed, 2026-12-29, on `a-stale-exclusion-is-an-error`, with [bug 1124](./1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md): an entry that matches nothing is an error since, so a page
  that shows one is red when copied. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24), on an invented project; the pages read as they stand on `eess-py-next`.
- **Severity:** Low. Documentation: the example as written cannot work. No false pass: the finding it means to excuse stays, the rule is red, and a notice says the exclusion matched nothing.
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-29

## Symptom

`docs/violation-reporting.md:233` shows an allow-list on a rule over modules, and `docs/migrating-to-1.0.md:745` and
`docs/migrating-to-1.0.md:760` show the same line, before and after:

```typescript
modules(p)
  .that()
  .resideInFolder('src/**')
  .should()
  .notImportFrom('**/legacy/**')
  .excluding('src/legacy-bridge.ts')
  .expectAllExcluded()
  .check()
```

A string is compared whole with a finding's element, its file and its message. For a module the element is the
file's base name and the file is its absolute path, so a path from the project's root equals none of the three.
Measured, with one finding in `src/components/OrderForm.tsx`:

| `.excluding(…)`                                | says                                                            |
| ---------------------------------------------- | --------------------------------------------------------------- |
| `'src/components/OrderForm.tsx'` (the guide's) | "Unused exclusion … matched zero violations"; the finding stays |
| `'OrderForm.tsx'`                              | excused                                                         |
| `/\/src\/components\/OrderForm\.tsx$/`         | excused                                                         |

The one string that works is the base name, which excuses every file of that name:
[bug 0387](../0387-a-basename-exclusion-waives-every-file-with-that-name.md), which has this run as dated evidence. So
the guide's form does nothing, and the form an author falls back to reaches too far; the pattern is the only one of the
three that says what is meant.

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
cat > excl.rules.mts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const rule = (text: string | RegExp, id: string) => modules(p).that().resideInFolder('src/components/**').should().onlyHaveTypeImportsFrom('src/core/http/generated/**').excluding(text).expectAllExcluded().rule({ id, because: 'the generated client is types to the browser' })
export default [rule('src/components/OrderForm.tsx', 'by-relative-path'), rule('OrderForm.tsx', 'by-base-name'), rule(/\/src\/components\/OrderForm\.tsx$/, 'by-pattern')]
EOF
npx eess-ts check excl.rules.mts; echo "exit $?"     # 1 of 3 rules failing: by-relative-path, with its "Unused exclusion"
```

## Root cause

The example was written for what an exclusion reads as, a file's path, and not for what it is compared with
(`matches`, `native/crates/eess-kernel-native/src/filters.rs:63`).

## Fix

Both pages show the pattern at the end of the file's path, `.excluding(/\/src\/legacy-bridge\.ts$/)`, and say what a string is
compared with. `docs/what-to-check.md` had a fourth such list, `'src/components/Icon.tsx'`, mended the same way. The section "An
exclusion that excludes nothing" of `docs/violation-reporting.md` names this as one of its causes. Whether a string should also
match a path from the project's root is still [bug 0387](../0387-a-basename-exclusion-waives-every-file-with-that-name.md)'s question.

## Verification

- [x] `docs/violation-reporting.md`, both places of `docs/migrating-to-1.0.md` and `docs/what-to-check.md` show an exclusion that excuses the
      finding of their own example: `packages/ts/tests/docs/exclusion-examples-exclude.test.ts` reads each list from its page and
      runs it, and shows that the form the pages had excuses nothing.

Deferred: none
