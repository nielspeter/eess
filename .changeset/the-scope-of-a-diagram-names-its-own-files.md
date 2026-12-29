---
'@nielspeter/eess-crossvalidate': minor
---

**A class that your `scope` excludes, but that was compared, no longer is: a finding can go quiet.** The `scope` of
`diagramMatchesCode` and `embeddedDiagramsMatchCode`, where its last level before `/**` ends in a star, left out the
classes of the files directly in each folder it names. `scope: '!src/core/*/**'` compared those classes although the text
excludes them, and now it does not.

**A check that was green can turn red, though you changed nothing.** With `scope: 'src/core/*/**'` a diagram that lacks a
class of `src/core/http/backend.ts` agreed with the code. It is reported now, by default in `diagramMatchesCode`, and in
`embeddedDiagramsMatchCode` with `completeness: 'both'`. And a diagram that holds the class is no longer told that it "has no matching TS class".

The script in the notes of `@nielspeter/eess-ts` for this release lists the files; give it your `scope`.
