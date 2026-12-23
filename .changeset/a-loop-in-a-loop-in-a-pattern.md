---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-md': patch
'@nielspeter/eess-mermaid': patch
---

A regular expression with a repeated group inside a repeated group is now matched as JavaScript
matches it (bug 0905). Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and
`@nielspeter/eess-binding` 1.0.4, and every dialect on them), such a pattern could:

- **match a name it does not match.** `/^(?:(?:aa|a)?){2}$/` takes at most four letters, and
  `classes(p).that().haveNameMatching(…)` with it also selected a class `aaaaa`. In a selector the rule
  then judged a subject it should not have; in a condition it passed a name it should have reported; in
  `.excluding()` it waived another finding.
- **never end.** `/(?:(a|)?)*b/` over a class `aaaac`, or `/^((app|lib|)?\/?)*\.txt$/` over
  `app.models`: the run hung and its memory grew, naming no rule and no pattern.
- **miss a name it matches**, rarely.

**A check that was green can turn red, and one that was red can turn green.** Who is affected: a rule
whose pattern has a group with `*`, `+`, `?` or `{…}` that holds another such group, where the inner
one can match in more than one way or can match nothing. So is a path glob with one extglob inside
another, such as `+(b|?(*(a)|b))`; other globs are not. `resideInFile('**/src/+(b|?(*(a)|b)).ts')` over
a project with a `src/aac.ts` never ended; it now passes that file over, as picomatch does. Any other
pattern answers as before.

**What to do now:** upgrade and run your checks. A new finding under such a rule was hidden before; one
that is gone came from the wrong match. A pattern that is slow in JavaScript itself, such as
`/(a+)+$/`, is still slow here.

eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.
