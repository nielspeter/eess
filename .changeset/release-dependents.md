---
'@nielspeter/eess-ts': patch
'@nielspeter/eess-crossvalidate': patch
---

eess-ts now depends on `@nielspeter/eess` `^1.0.1`, and eess-crossvalidate's peer floors on eess-md,
eess-mermaid and eess-ts are `>=1.0.1`, the versions that carry this release's fixes (bugs 0698 to
0709), so neither resolves beside a sibling without them.
