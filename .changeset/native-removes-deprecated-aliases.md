---
'@nielspeter/eess-ts': major
---

**Breaking (@nielspeter/eess-ts):** the eleven deprecated aliases are removed. Each was another name
for a form that stays; write the form instead:

| removed                                                        | write instead                                         |
| -------------------------------------------------------------- | ----------------------------------------------------- |
| `classes(p)….should().shouldResideInFile(glob)`                | `….should().resideInFile(glob)`                       |
| `classes(p)….should().shouldResideInFolder(glob)`              | `….should().resideInFolder(glob)`                     |
| `classes(p)….should().conditionHaveNameMatching(re)`           | `….should().haveNameMatching(re)`                     |
| `classes(p)….should().shouldExtend(name)`                      | `….should().extend(name)`                             |
| `classes(p)….should().shouldImplement(name)`                   | `….should().implement(name)`                          |
| `classes(p)….should().shouldHaveMethodNamed(name)`             | `….should().haveMethodNamed(name)`                    |
| `types(p)….should().conditionHaveNameMatching(re)`             | `….should().haveNameMatching(re)`                     |
| `functions(p)….should().conditionHaveNameMatching(re)`         | `….should().haveNameMatching(re)`                     |
| `modules(p)….should().notImportFromCondition(...globs)`        | `….should().notImportFrom(...globs)`                  |
| `modules(p)….should().notImportFromConditionWithOptions(g, o)` | `….should().notImportFromWithOptions(g, o)`           |
| `fromArrowVariableDeclaration(node)`                           | `fromFunctionInitializerDeclaration(node)` (bug 0224) |

Only the builder methods go. The standalone conditions of the same names stay, as before:
`shouldExtend()`, `shouldImplement()`, `shouldHaveMethodNamed()` and `conditionHaveNameMatching()`
handed to `.should(…)` or `satisfy(…)`.

To migrate: a rule file that still calls one of them fails to load with
`… is not a function`; rename the call as above. Each replacement asserts exactly what its alias did,
so verdicts and findings do not change.

`crossLayer()` is no longer marked deprecated: use `crossProject()` for pairings that are key
equality, and `crossLayer()` for the rest (a mapping that is not key equality,
`satisfyPairCondition`, or 3+ layers in one rule).
