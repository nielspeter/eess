# Proposal 047 — ts: a call by its import, and a target by its kind

**State:** Draft — filed 2026-12-30, not reviewed, no ruling. Surveyed in eess-ts's description and the records; the stopgap was run on the released package; no design spiked.
**Priority:** Medium — a rule that forbids a call misses most ways to write it, and says nothing of it. The word promises text, so it is a missing word and not a defect.
**Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30.
**Affects:** `@nielspeter/eess-ts`: a matcher beside `call()`, and the arguments of `importFrom`, `notImportFrom`, `onlyImportFrom`, `dependOn` and `notDependOn`. Nothing in the kernel.

## Problem

Two halves of one question: which thing does a string in a rule name?

- **A. A call.** "Nobody runs a shell": `notContain(call('exec'))` compares the text before the parentheses. An import under another name, or through the module's name, is not found.
- **B. A target.** `notImportFrom('fs')`, `notImportFrom('src/db/**')` and `notImportFrom('knex')` are one kind of string, for a module of Node's own, a file of the project
  and a package. The engine tries the string on the path and on the text of each import, and a rule cannot say which it meant, nor "any package", nor "anything of Node's".

They are one proposal because A needs B's answer: "`exec` of `node:child_process`" names a module first.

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

**The stopgap** is a `definePredicate` of eight lines that asks each call's symbol, follows an alias and compares the name and the file that declares it. It gives the
right four answers where `@types/node` is installed. Without it the module has no declaration, and the predicate answers "no" for each call: a pass.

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
- **The stopgap on the page**, with what it needs (`@types/node`) said.

## Acceptance criteria

- **A:** the four rows above. Break classes: the callee's text is compared; an alias is followed one step and a second is not; a local of the same name is taken for it.
- **A call that may be it and cannot be followed is a cause, never a pass** ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)): the module does not resolve, or a function is passed on in a variable.
- **A name the module does not export fails the rule** ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) clause 2, Proposed), where the module's exports are known.
- **B:** `packages('knex')` finds the import under npm, pnpm and yarn's layouts, and does not find `src/knex/`; `files('src/db/**')` does not find a package. Break class: the kinds are
  one string again. `thirdParty()` finds a package that is not installed, or says that it cannot tell.
- **No type checker is loaded** for a rule that uses these words alone, or the cost is measured and said ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).

## Open questions

- **Which names** the family has: eess-py says `modules_named`, `stdlib`, `third_party`; eess-rs `thirdParty`. One word for one thing, where the thing is one.
- **How a call is followed:** by the engine's own reading of imports and exports, or by TypeScript's checker, which also follows a variable and costs a load.
- **What `workspace:` packages are:** third party, or the project's own.
- Where the list of Node's own modules comes from: decided in [bug 1240](../bugs/fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md), it stands in the engine. A word needs those with the prefix alone as well.
- Whether A and B are one plan or two. B stands without A.

## Scope

Calls and imports by the name of what they mean. Not: what a call reaches through other calls, the methods of an object by its type, or any change of what `call()`, `access()` and a plain string mean.
