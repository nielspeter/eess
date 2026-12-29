# Bug 1119: the dead-glob finding's remedy for a parenthesis leaves a folder's own files out

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24), on an invented project; the words read at the release's sources.
- **Severity:** Medium. The finding is right and red; its remedy, followed to the letter, gives a rule that is green and judges fewer files than the folder holds, in silence. A remedy that narrows a rule is worse than none.
- **Origin:** self-found · found by this repository's own agent while it answered a second Python adopter's question on holding a Next.js App Router site with eess-ts, 2026-12-28; reproduced here on an invented project
- **Reported:** 2026-12-28

## Symptom

`resideInFolder('src/app/(staff)/**')` fails, as it should, and says: "a literal "(", ")", "{", "}" or "!" in a folder
name is being read as pattern syntax rather than a literal character, in which case match that level with "\*" instead".
The folder holds `layout.tsx` and `rota/page.tsx`. What each way of writing it selects:

| `resideInFolder(…)`        | selects                                                 |
| -------------------------- | ------------------------------------------------------- |
| `'src/app/*staff*/**'`     | `rota/page.tsx` only: **`layout.tsx` is left out**      |
| `'src/app/*/**'`           | the two `page.tsx` of both groups: neither `layout.tsx` |
| `'src/app/\\(staff\\)/**'` | `layout.tsx`, `rota/page.tsx`                           |
| `'src/app/[(]staff[)]/**'` | `layout.tsx`, `rota/page.tsx`                           |

The rule is then green with one subject fewer, and nothing says so. In an App Router project the file left out is the
route group's own `layout.tsx`, which is the file a rule about the group is most about.

What works is to escape: `\\(staff\\)` in a JavaScript string, or `[(]staff[)]`. Neither the finding nor
`docs/core-concepts.md` says so.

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
cat > folders.rules.mts <<'EOF'
import { modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const names = (glob: string) => { try { return modules(p).that().resideInFolder(glob).subjects().map((f: any) => f.getFilePath().replace(process.cwd() + '/', '')) } catch (e) { return String((e as Error).message).slice(0, 80) } }
for (const glob of ['src/app/*staff*/**', 'src/app/*/**', 'src/app/\\(staff\\)/**', 'src/app/[(]staff[)]/**', 'src/core/http/**', 'src/core/*/**']) console.log(JSON.stringify(glob), JSON.stringify(names(glob)))
export default []
EOF
npx eess-ts check folders.rules.mts 2>&1 | grep '^"'
```

## Root cause

The words are at `native/crates/eess-ts-native/src/vacuity.rs:965`. They were written for a folder's name; the remedy
they give meets a property of the glob language that `resideInFolder` makes visible.

`resideInFolder` asks of a file's folder path, not of the file's. A glob that ends `name/**` holds for the folder
`name` itself; one whose last named level ends in a wildcard does not: picomatch 4 answers `true` for
`isMatch('src/core/http', 'src/core/http/**')` and `false` for `isMatch('src/core/http', 'src/core/*/**')`, and eess-ts
selects accordingly (the last two lines the reproduction prints: `'src/core/http/**'` selects `backend.ts` and
`generated/client.ts`, `'src/core/*/**'` selects `generated/client.ts` alone). So "match that level with `*`" turns "this folder and
all below it" into "all below it".

That second fact is wider than this finding's words: any `resideInFolder('…/*/**')` leaves out the files that lie
directly in each folder the `*` names. It is the cause here, and a record of its own:
[bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md).

## Fix

Not built. The finding says to escape the character, and shows both ways of writing it, in the host's string syntax.
It does not offer `*`. `docs/core-concepts.md`'s table of how a path is named gains the row.

## What a neighbouring fix changed here (2026-12-28)

[Bug 1118](./fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s
fix changes this finding in the one case the Symptom shows: where a folder of the name the glob is written like is
there, the finding names that folder and the escaped forms (`"src/app/\\(staff\\)/**"` or
`"src/app/[(]staff[)]/**"`, each matched against the folder before it is offered) and no longer says "match that
level with `*`". Its test is `names the escaped form in a selector's dead-glob finding, not a wildcard`
(`packages/ts/tests/core/a-glob-that-misreads-a-folders-name.test.ts`), red before that fix, and the same test
selects every file of the folder with the escaped form. `docs/core-concepts.md` has "A folder whose name holds glob
characters".

What stays here: the sentence for a path that is not on disk at all (`on_disk_advice`, the `Absent` words) still
ends "in which case match that level with `*` instead". It is in 498 recorded lines of 41 case files, so rewording
it is a set of decided answers of its own. The docs part does not speak of a leading `!`.

## Verification

- [ ] Red test written first: the finding of a selector whose glob holds a literal parenthesis names the escaped form and does not say "match that level with `*`"; red today.
- [ ] The escaped form it names selects every file of the folder, in the same test.
- [ ] `docs/core-concepts.md` says how a `(`, `)`, `{`, `}` or `!` in a folder's name is written.
- [x] done-otherwise: what `resideInFolder('a/*/**')` selects of the files directly in `a/b` is [bug 1126](./fixed/1126-a-folder-glob-that-ends-in-a-wildcard-level-leaves-out-the-files-directly-in-each-folder.md), a record of its own, so that this one closes with its own fix.

Deferred: none
