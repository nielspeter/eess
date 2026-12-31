# Proposal 044 — ts: a module is selected by its directive, and a rule follows what it imports

**State:** Draft — filed 2026-12-28, not reviewed, no ruling. Input only: surveyed in eess-ts's description and the existing proposals; the stopgap was run on `@nielspeter/eess-ts` 1.0.7 on an invented project. The need of half B was spiked 2026-12-31 with [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md); no design was built.
**Priority:** Low — both can be written today with a predicate of the author's own, in about fifteen lines, and no verdict of a rule that is judged today moves. An App Router project writes those fifteen lines for its first rule.
Half B, since 2026-12-31: by Next.js's documents the adopter's build holds its rule already, and the condition is taken up with [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md#when-to-take-it-up), as one word: `notLoad`.
**Origin:** inbound · a second Python adopter's question on holding its Next.js App Router site with eess-ts, 2026-12-28, answered by a run of the released package on an invented project.
**Affects:** `@nielspeter/eess-ts` (`modules(p).that()`, and a condition beside `notImportFrom`). Nothing in the kernel.

## Problem

In an App Router project a file is browser code or server code by a directive on its first line, `"use client"` or
`"use server"`, and not by its folder. The rule every such project has is "browser code does not import the server's
helper". It needs two things eess-ts has no word for:

- **A.** Select the modules that begin with a directive.
- **B.** Follow the boundary: a file without the directive that a client file imports is browser code too, at any
  depth.

## Evidence

Run 2026-12-28 on `@nielspeter/eess-ts` 1.0.7 (`@nielspeter/eess` 1.0.6, from npm, TypeScript 5.9.3, Node 24), an
invented Next-shaped project.

The stopgap, which works and was planted against:

```typescript
const isClient = (file: SourceFile): boolean =>
  /^(['"])use client\1;?$/.test(file.getStatements()[0]?.getText() ?? '')
const areClientComponents = definePredicate<SourceFile>('begin with "use client"', isClient)

let browser: Set<string> | undefined
const browserCode = (any: SourceFile): Set<string> => {
  if (browser) return browser
  const todo = any.getProject().getSourceFiles().filter(isClient)
  browser = new Set(todo.map((file) => file.getFilePath()))
  for (let file = todo.pop(); file; file = todo.pop()) {
    const imported = [...file.getImportDeclarations(), ...file.getExportDeclarations()].filter(
      (d) => !d.isTypeOnly(),
    )
    for (const to of imported.map((d) => d.getModuleSpecifierSourceFile())) {
      if (to && !browser.has(to.getFilePath())) {
        browser.add(to.getFilePath())
        todo.push(to)
      }
    }
  }
  return browser
}
const areBrowserCode = definePredicate<SourceFile>('are browser code', (file) =>
  browserCode(file).has(file.getFilePath()),
)

modules(p).that().satisfy(areBrowserCode).should().notImportFrom('src/core/http/backend.ts')
```

The native view answers each call it makes (`getStatements`, `getImportDeclarations`,
`getModuleSpecifierSourceFile`, with path aliases resolved). `file.getReferencingSourceFiles()`, which would walk the
other way, is refused by name.

What the fifteen lines cost the author: the walk is theirs to get right (a re-export, a type-only import, a dynamic
`import()`, which the lines above do not follow), it is written again in each project, and its findings say "are
browser code" and not by which chain of imports a file became so.

The survey:

- No predicate of eess-ts's description reads a directive or a file's first statement.
- No condition in the family follows an import through another module. That ask is
  [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md), filed for eess-py, whose
  open question was whether it is the family's: "eess-ts's `notDependOn` has the same direct reading, and no adopter of
  eess-ts has asked." One now has, and that record has this as dated evidence. B is that ask seen from the selecting
  side: not "what does this module reach" but "which modules are reached from these".

**Added 2026-12-30: B is one design with [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md), for both dialects.** Neither eess-ts nor eess-py can say "does not reach
through others", and each has an adopter who asked. Whichever is reviewed first, the other is ruled with it: one word, one meaning, a plan for each engine. A is eess-ts's alone and waits for neither.

**Added 2026-12-31: what the spike says of B.**

- **The adopter's rule has a holder already.** The site's server file begins with `import "server-only"`. By [Next.js's documents](https://nextjs.org/docs/app/getting-started/server-and-client-components#preventing-environment-poisoning), the build fails where a Client Component imports such a file. How that acts through another file was not read there, and no build was run. [The guide](../../docs/modules.md#what-a-module-loads) names it.
- **The design is in [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md#proposed-api)**: the condition, `notLoad`, and not a predicate. With A, or a predicate of the author's own for the directive, the rule reads
  `modules(p).that().satisfy(areClientComponents).should().notLoad('src/core/http/backend.ts')`, and its finding names the way.
- **An `import()` made later is not on the way**, and a type-only import neither. A re-export is.
- Over 70 import rules of four TypeScript projects, 19 are about what is loaded or shipped, and none of the 19 would find more today inside its own project if it followed imports.

## Proposed API

Shapes to argue with; none is designed.

- **A.** `modules(p).that().haveDirective('use client')`.
- **B.** A predicate over what is reached: `modules(p).that().areImportedBy(haveDirective('use client'), { transitively: true })`;
  or 037's condition, written the other way round: the client modules `should().notReach('src/core/http/backend.ts')`.

## Alternatives considered

- **Leave both to `definePredicate`** (today). It works; each project writes the walk and its mistakes.
- **A recipe on the guide's page** with the lines above, and no word. The cheapest; it keeps the walk the author's.
- **A preset for Next.js**, in a package of its own ([ADR-006](../../adr/006-framework-rules-architecture.md): rules
  are code, a framework's rules are their own package). It would need A and B, or the same lines inside it.

## Acceptance criteria

- **A:** a module whose first statement is the directive is selected; one where the text stands second, or in a
  comment, or in a string that is no statement of its own, is not. Break class: a text search of the file.
- **B:** over a client file that imports `a.ts`, which imports `b.ts`, which imports the server's helper, the rule is
  red and the finding names the chain. Break classes: the walk stops at the first module without the directive; a
  type-only import is followed; a cycle does not end. An import on the way that does not resolve is said, never
  passed over ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).
- A rule that selects no module by the directive says so as any empty selection does.

## Open questions

- ~~Whether B is 037's condition or a predicate of its own; they are one walk.~~ The condition, since 2026-12-31.
- ~~Whether a dynamic `import()` is on the way, and a re-export.~~ The first is not and the second is, since 2026-12-31.
- What an import that does not resolve is on the way: [proposal 037](./037-py-a-module-does-not-reach-another-through-the-modules-it-imports.md#open-questions) asks it.
- Whether a directive is eess-ts's to know, or a framework preset's.

## Scope

Two asks from one question. Not: globs with parentheses in them
([bug 1118](../bugs/fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md),
[bug 1119](../bugs/1119-the-dead-glob-findings-remedy-for-a-parenthesis-leaves-a-folders-own-files-out.md)).
