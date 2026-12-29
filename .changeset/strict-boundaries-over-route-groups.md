---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

`strictBoundaries` works over folders whose names a glob reads as another pattern, such as the route groups `(shop)` and
`(staff)` of a Next.js App Router project, `[...rest]` and `{a,b}`. It made a glob of each folder's name as it is, so
`no-cross-boundary` failed for every such folder with a finding that told you to rewrite a glob you never wrote, and
the only way out was to turn the rule off.

**A check that was green can turn red, though you changed nothing.** Who: a project with such folders whose
`no-cross-boundary` is turned off. The preset's other rules could not fail for those folders, and now can: with
`folders: 'src/app/*'`, an import from shared code or a test into a route group is reported as into any other boundary.
If you had turned a rule off for this, turn it on again.

A folder that a glob reads by its own name, `[slug]` and `@slot` among them, is written as before, and a baseline over
it still holds. A project that lies in a folder of the first kind, `my-app (copy)`, could not use the preset at all; a
baseline taken in a checkout of another name does not match there, so take it again.
