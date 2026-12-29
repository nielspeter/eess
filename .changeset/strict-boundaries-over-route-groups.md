---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

`strictBoundaries` works over folders whose names a glob reads as syntax, such as the route groups `(shop)` and
`(staff)` of a Next.js App Router project. It made a glob of each folder's name as it is, so every rule about such a
folder failed with a finding that told you to rewrite a glob you never wrote, and the only way out was to turn the rule
off.

**A check can turn from that finding to a real one.** With `folders: 'src/app/*'`, an import from one route group into
another is now reported as any other boundary's is. If you had turned a rule off for this, turn it on again.
