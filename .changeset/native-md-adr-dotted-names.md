---
'@nielspeter/eess-md': major
---

`adrEnforcement`'s `adr/citations-resolve` no longer reads a dotted name in a Mechanism cell as a cited file (bug 0447). A backticked name is a file when it has a `/`, starts with a dot, or ends in a file's extension (`vitest.config.ts`, `package.json`); `` `it.skip` ``, `` `describe.each` ``, `` `process.env` `` and `` `1.2` `` were reported as missing files. A missing path is still reported. A caller that turned `verifyCitations` off for these false reports can turn it back on.
