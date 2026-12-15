---
'@nielspeter/eess-binding': patch
---

A resolution eess-ts makes while it judges a rule no longer answers from a package's manifest or a
module check read earlier in the process (bug 0721): the resolver that reads a package's `exports` for
its types alone is made for each call, and whether a declaration file is a module is kept by the file's
stamp and asked again once the file changed.
