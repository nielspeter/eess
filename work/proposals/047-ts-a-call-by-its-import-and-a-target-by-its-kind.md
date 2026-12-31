# Proposal 047 — ts: a call by its import, and a target by its kind

**State:** Draft — filed 2026-12-30, not reviewed, no ruling. Surveyed in eess-ts's description and the records. The need and the way of half A were spiked 2026-12-31 on real projects; no design was built.
**Priority:** Medium for half B, Low for half A — a rule that forbids a call misses most ways to write it, and says nothing of it; the word promises text, so it is a missing word and not a defect.
Half A is Low since the spike: no real rule passes over a call today, and [the guide](../../docs/body-analysis.md#ban-a-function-that-is-imported) says how to forbid the name, which finds what `call()` does not. When to take it up is said [below](#when-to-take-up-half-a).
**Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30.
**Affects:** `@nielspeter/eess-ts`: a matcher beside `call()`, and the arguments of `importFrom`, `notImportFrom`, `onlyImportFrom`, `dependOn` and `notDependOn`. Nothing in the kernel.

## Problem

Two halves of one question: which thing does a string in a rule name?

- **A. A call.** "Nobody runs a shell": `notContain(call('exec'))` compares the text before the parentheses. An import under another name, or through the module's name, is not found.
- **B. A target.** `notImportFrom('fs')`, `notImportFrom('src/db/**')` and `notImportFrom('knex')` are one kind of string, for a module of Node's own, a file of the project
  and a package. The engine tries the string on the path and on the text of each import, and a rule cannot say which it meant, nor "any package", nor "anything of Node's".

They were filed as one because A names a module first: "`exec` of `node:child_process`". The spike found that neither waits for the other: a module is named to `callOf` as an import writes it.

## Evidence

**A**, run 2026-12-30 on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, from npm, TypeScript 5.9, Node 24) and eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13):

| the call                                                  | eess-ts, `notContain(call('exec'))` | eess-py, `not_call("subprocess.run")` over the same forms |
| --------------------------------------------------------- | ----------------------------------- | --------------------------------------------------------- |
| `import { exec } from 'node:child_process'`; `exec('ls')` | finds                               | finds                                                     |
| `import { exec as run } …`; `run('ls')`                   | **misses**                          | finds                                                     |
| `import * as cp …`; `cp.exec('ls')`                       | **misses**                          | finds                                                     |
| `const exec = (s) => s` in the file; `exec('ls')`         | **finds, and it is another**        | passes                                                    |

That `call()` is a text match is decided ([bug 0301](../bugs/fixed/0301-security-rules-match-one-spelling-and-the-floor-inherits-it.md): "`call()` and `access()` keep promising a
text match, because adopters' own rules depend on it"), and this asks for no change of it. eess-ts's own security rules read `eval`, `Function`, `console` and
`process.env` by the name they mean, through matchers that no adopter can call.

**The need**, spiked 2026-12-31 on copies of real projects, with TypeScript's checker as the comparison. Of their 301 rules over TypeScript, 106 name a call, a member or a piece of source text, or select calls:

| What a rule means                                      | Rules | They forbid | They require |
| ------------------------------------------------------ | ----- | ----------- | ------------ |
| a function imported from a package or from Node        | 5     | 3           | 2            |
| a function or value of the project, imported, one name | 15    | 2           | 13           |
| imported classes, by a pattern over their names        | 4     | 4           | 0            |
| a function of the same file                            | 4     | 0           | 4            |
| a global                                               | 14    | 14          | 0            |
| a method or a member of a value                        | 37    | 23          | 14           |
| a pattern over the source text                         | 15    | 15          | 0            |
| calls selected by their receiver or method             | 12    | -           | -            |

- `callOf` is for the first two rows, 20 rules. Where the call is required, an import under another name is a false red and is seen. **Only the 5 that forbid can pass in silence, and none of them passes over a call today.** Nor is any find of theirs another function of the same name.
- Three authors met the hole. One says in the rule file that an import under another name escapes, and accepts it. Two closed it by hand, and both forbid the **name** wherever it stands in the code, not the call. None follows an import to a function.
- The form that is common is a module of Node used whole, `fs.readFileSync()`: of 538 calls to Node's functions in source files, 95 are not under the function's bare name (17.7%), and 3 of these are renamed imports.

**What takes the place of `callOf`** is the name, for a file that imports a function must write the name that it is exported by: a matcher of four lines, with a table of the forms, stands in
[the guide](../../docs/body-analysis.md#ban-a-function-that-is-imported) and is run by a test. It needs no types. The stopgap that stood here, a `definePredicate` that asks each call's symbol, does: without `@types/node` the
module has no declaration, and it answers "no" for each call, a pass. Each function that the projects' source imports from a package or from Node, taken as if it were forbidden:

| the rule                                      | functions | files that call it | of these missed | files found without such a call |
| --------------------------------------------- | --------- | ------------------ | --------------- | ------------------------------- |
| `call('name')`                                | 283       | 1,050              | **67**          | 19                              |
| `call(/(^\|\.)name$/)`                        | 283       | 1,050              | 3               | 174                             |
| the name, in the files that import the module | 266       | 1,027              | **0**           | 40, of 11 functions             |

One library is left out, whose functions are all called through its namespace. What the name does not find is a call through a module of the project's own that hands the function on under another name; one project of the five has such calls.

**The way.** The engine reads each import's bindings, what a namespace is taken apart into and where a module is handed on (for `noUnusedExports`), and follows a re-export (for `extend()`). That answers 43,204 of the 43,888 calls to an imported function
of a package or of Node, and 631 more if a package's own `export * as x` is read. TypeScript's checker adds at most 53, for about 20 seconds and 1.25 GB on the largest program. What is missing is a matcher that is asked after the names are read: `call()`
and the others are compared by text while a file is parsed, in four places.

**A framework that imports by itself.** In the one project whose author names the hole, nine server files call the framework's functions with no import at all. `callOf` would pass over a call of that kind, and `call()` finds it.

**The size of half A**, from reading the code and uncertain by a third: nine tasks of about an hour. It cannot ship in halves, for until the causes are built it is a word that passes in silence.

**Beside it:** the notice of `expression()` says "Prefer call(), access(), or newExpr()", which for a ban on an imported function leads from a matcher that finds an import under another name to one that does not. And a rule over `functions()` refuses a matcher of one's own with the words "a matcher was expected", which do not say that.

**B.** One string for a path and for a package has been the cause of a line of bugs:
[bug 0349](../bugs/fixed/0349-a-path-shaped-dependency-ban-passes-silently-under-pnpm-and-yarn.md),
[bug 1118](../bugs/fixed/1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md),
[bug 1181](../bugs/fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md),
[bug 1189](../bugs/fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) and
[bug 1240](../bugs/fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md), fixed; and, open,
[bug 1193](../bugs/1193-only-import-from-with-a-dot-and-two-stars-cannot-fail.md),
[bug 1194](../bugs/1194-an-import-glob-of-dots-alone-is-silent.md),
[bug 1195](../bugs/1195-an-import-by-a-paths-alias-that-leads-to-no-source-file-has-no-path.md) and
[bug 1196](../bugs/1196-three-imports-whose-path-is-not-the-file-that-is-named.md).

**What there is.** No word of eess-ts's says "a package" or "Node's own": `notImportFrom('node_modules/**')` finds nothing, and `'**/node_modules/**'` finds an installed
package that resolves. eess-py has four words for a target, `files()`, `modules_named()`, `stdlib()` and `third_party()`, and `only_import(files("app/domain/**"), stdlib())` is its rule for a
domain that stands alone. [Plan 1100](../plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md) gives eess-rs `cratesNamed()` and `thirdParty()`.

## Proposed API

Shapes to argue with; none is designed.

```typescript
functions(p).should().notContain(callOf('node:child_process', 'exec'))

modules(p)
  .that()
  .resideInFolder('src/domain/**')
  .should()
  .onlyImportFrom(files('src/domain/**'), builtins())
modules(p)
  .that()
  .resideInFolder('src/ui/**')
  .should()
  .notImportFrom(packages('knex', '@aws-sdk/*'), builtins('fs'))
modules(p).that().resideInFolder('src/kernel/**').should().notImportFrom(thirdParty())
```

- `callOf(module, name)` is a matcher as `call()` is, for `contain`, `notContain`, `useInsteadOf` and `within`. It finds the call by a named import, one under another name, the
  namespace, the default export and a re-export of the project's own. `accessOf` would follow for a value that is read.
- A target that says its kind is asked of that kind alone. A plain string goes on meaning what it means.
- `builtins('fs')` is `fs` and `node:fs`, one module.

## Alternatives considered

- **Change `call()`.** Decided against, above.
- **`calls(p).that().resolveTo(…)`**, a filter on the subject `calls` alone. It does not reach `functions(…).should().notContain(…)`, which is where the rules are.
- **Export the matchers of the security rules** (`globalCall`, `chainOf`). They answer for a global's name, not for an import.
- **Ban the import and not the call**, `notImportFrom('node:child_process')`. Right where nobody may use the module; it cannot say "`exec`, but not `execFile`".
- **The name in place of the call**, a matcher of four lines on the page: built 2026-12-31, and the reason that half A can wait. As a word of eess-ts's own it would be two tasks, for the day the four lines are seen copied.

## Acceptance criteria

- **A:** the four rows above. Break classes: the callee's text is compared; an alias is followed one step and a second is not; a local of the same name is taken for it.
- **What cannot be followed is a cause, never a pass** ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), **and it is asked at the import, not at the call:** the module does not resolve, or the imported function is handed on (`promisify(exec)`, `const run = exec`). A call through a parameter or a variable is no cause by
  itself. There are 5,453 of these in the projects, and any of them "may be it", so each rule would be red. The function is handed on in 2 of 221 bindings of Node's functions in source files, and in 33 of 996 of packages'.
- **A function that a framework gives with no import** is found, or the guide says that `call()` is needed beside.
- **A name the module does not export fails the rule** ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) clause 2, Proposed), where the module's exports are known.
- **B:** `packages('knex')` finds the import under npm, pnpm and yarn's layouts, and does not find `src/knex/`; `files('src/db/**')` does not find a package. Break class: the kinds are
  one string again. `thirdParty()` finds a package that is not installed, or says that it cannot tell.
- **No type checker is loaded** for a rule that uses these words alone, or the cost is measured and said ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).

## Open questions

- **Which names** the family has: eess-py says `modules_named`, `stdlib`, `third_party`; eess-rs `thirdParty`. One word for one thing, where the thing is one.
- How a call is followed: by the engine's own reading of imports and exports, which the spike found to answer all but 53 calls of 43,888. The checker follows no variable either.
- **What `workspace:` packages are:** third party, or the project's own.
- Where the list of Node's own modules comes from: decided in [bug 1240](../bugs/fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md), it stands in the engine. A word needs those with the prefix alone as well.
- Whether A and B are one plan or two: two, by the spike. Neither needs the other.

## When to take up half A

When a rule of a real project must forbid a function whose name is common, in files that use its module for something else, and the name gives false finds there. That, a name that is misspelt (the four lines pass in silence, as `call()` does) and
a function handed on by the project under another name are what `callOf` can say and the name cannot.

## Scope

Calls and imports by the name of what they mean. Not: what a call reaches through other calls, the methods of an object by its type, or any change of what `call()`, `access()` and a plain string mean.
