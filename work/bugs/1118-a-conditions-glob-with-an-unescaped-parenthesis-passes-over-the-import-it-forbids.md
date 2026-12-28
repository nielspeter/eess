# Bug 1118: a condition's glob with an unescaped parenthesis passes over the import it forbids

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (`@nielspeter/eess` 1.0.6, `eess-binding` 1.1.0, from npm, TypeScript 5.9.3, Node 24), on an invented project; the cause read at the release's sources. No red test written.
- **Severity:** High — **false green**, in released code. `notImportFrom('src/app/(staff)/**')` examines the module, finds nothing and passes while the module imports a file of that folder. The glob is not a slip of the hand: `(name)` is how a Next.js App Router project names a route group, and "the two route groups do not import each other" is the first rule such a project writes about them. Nothing in the run says the glob matched no file. Graded as the family grades a pass over what a rule forbids ([bug 1040](./fixed/1040-an-answer-of-another-kind-passes-a-document-or-a-line-over.md), [bug 1112](./fixed/1112-a-row-function-that-answers-no-list-passes-every-row.md)); [bug 1042](./1042-a-glob-whose-text-can-never-match-passes-a-rule-of-absence.md), its nearest kin, is Medium for texts that read as slips.
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project
- **Reported:** 2026-12-28

## Symptom

`src/app/(shop)/home/page.tsx` imports `@/app/(staff)/layout`. Rules over that one file:

| the condition                                                             | says                                           |
| ------------------------------------------------------------------------- | ---------------------------------------------- |
| `notImportFrom('src/app/(staff)/**')`                                     | **examined 1, found 0**                        |
| `notImportFrom('**/(staff)/**')`                                          | **examined 1, found 0**                        |
| `notImportFromWithOptions(['src/app/(staff)/**'], { ignoreTypeImports })` | **examined 1, found 0**                        |
| `onlyHaveTypeImportsFrom('src/app/(staff)/**')`                           | **examined 1, found 0**, with a notice (below) |
| `onlyImportFrom('src/app/(shop)/**')`                                     | examined 1, found 1: red, the safe way         |
| `notImportFrom('src/app/\\(staff\\)/**')`, `'src/app/[(]staff[)]/**'`     | examined 1, found 1                            |
| `notImportFrom('src/app/(staff)/layout.tsx')` (no wildcard)               | examined 1, found 1                            |

The matcher reads `(staff)` as a group, so the first glob asks for `src/app/staff/**`. picomatch 4 answers the same of
the same text (`isMatch('src/app/(staff)/layout.tsx', 'src/app/(staff)/**')` is false, and true of
`'src/app/staff/layout.tsx'`), so the reading is the family's glob language and not a fault of the matcher.

**The same text in a selector is caught.** `resideInFolder('src/app/(staff)/**')` fails with the unsuppressable "can
never match anything in this project" finding, which names the parentheses. So an author mends the selector, leaves
the same text in the condition beside it, and has a rule that reads right and cannot fail.

Three conditions pass in silence or nearly: `notImportFrom`, `notImportFromWithOptions`, and
`onlyHaveTypeImportsFrom`, whose run does print "1 allowlist rule passed without testing a single edge" on stderr and
exits 0. `onlyImportFrom` fails, because an allow-list that matches nothing forbids everything.

**The other dialects do not share it** (one run each, released packages): eess-py's
`not_import(files("depot/(staff)/**"))` fails the rule with "this rule's target files(…) names no file", and eess-md's
`corpus(roots=["docs/(old)/**"])` and `reside_in_folder("docs/(old)/**")` each fail as having loaded or examined
nothing.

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
cat > globs.rules.mts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const found = (rule: any) => { try { const v = rule.violations(); return `examined ${v.examined}, found ${v.length}` } catch (e) { return String((e as Error).message).split('\n')[0].slice(0, 120) } }
const home = () => modules(p).that().resideInFile('src/app/\\(shop\\)/home/page.tsx').should()
for (const glob of ['src/app/(staff)/**', '**/(staff)/**', 'src/app/\\(staff\\)/**', 'src/app/[(]staff[)]/**', 'src/app/(staff)/layout.tsx']) console.log('notImportFrom', JSON.stringify(glob), found(home().notImportFrom(glob)))
console.log('notImportFromWithOptions', found(home().notImportFromWithOptions(['src/app/(staff)/**'], { ignoreTypeImports: true })))
console.log('onlyHaveTypeImportsFrom', found(home().onlyHaveTypeImportsFrom('src/app/(staff)/**')))
console.log('onlyImportFrom', found(home().onlyImportFrom('src/app/(shop)/**')))
console.log('resideInFolder', found(modules(p).that().resideInFolder('src/app/(staff)/**').should().notImportFrom('src/core/**')))
export default []
EOF
npx eess-ts check globs.rules.mts 2>&1 | grep -E '^(notImport|onlyHave|onlyImport|resideIn)'
```

## Root cause

A rule's globs are told apart by what they name, and one kind is never asked of the disk: "An import target or a
string literal: never read against the project's paths" (`Kind::Other`,
`native/crates/eess-ts-native/src/vacuity.rs:23`). The finding of a glob that can never match is made for a selector
(`dead_selectors`, `native/crates/eess-ts-native/src/vacuity.rs:1079`) and for no condition. That is on purpose: a rule
of absence may match nothing by design, since the code it forbids may be gone.

What that leaves unasked is whether the glob's text can name the file the author sees. Here it cannot: the folder
`src/app/(staff)` is on the disk, and the glob written with its name matches nothing in it.

[ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), clause 3, names this gap
and does not close it: "An absence rule (`.notExist()`, `notImportFrom`) may match nothing by design; telling 'nothing
because the code is gone' from 'nothing because the glob is broken' is the existing dead-glob machinery's job, not this
ADR's." The ADR is Proposed, and says of itself that "nothing below binds". The machinery it hands the job to does not
read a condition's glob. [Bug 1042](./1042-a-glob-whose-text-can-never-match-passes-a-rule-of-absence.md) lists texts
that can never match any path; this text can match a path (`src/app/staff/…`), so it is not on that list and would not
be caught by it.

## Fix

Not built; the direction only. A condition's glob that holds a `(`, `)`, `{`, `}` or a leading `!` which the matcher
reads as syntax, where the project or the disk holds a folder of that literal name, is a finding of the rule itself,
unsuppressable, that says how to write the name (`\\(staff\\)` or `[(]staff[)]`). It is decided by the name on the
disk and not by whether the glob matches something, so a rule of absence over code that is gone still passes.

## Verification

- [ ] Red test written first, through `rule.check()` and `eess-ts check`: `notImportFrom('src/app/(staff)/**')` over the project above does not pass; red today.
- [ ] The same for `notImportFromWithOptions` and `onlyHaveTypeImportsFrom`, and for `dependOn`'s family where they take a glob.
- [ ] A rule of absence over a folder that is not there, with no such literal name on the disk, still passes.
- [ ] A sabotage row for the branch that decides.

Deferred: none
