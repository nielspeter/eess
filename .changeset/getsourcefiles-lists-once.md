---
'@nielspeter/eess-ts': patch
---

A project's `getSourceFiles()` asks the engine for its files once, not on every call (bug 0705): a later
call costs about 0.1 ms where each read the whole project again (about 175 ms for 770 files). As on
0.16.0, one `project()` lists its files once; a file added to the project afterwards is listed after
`resetProjectCache()`, the documented way to make a project read the disk again. 1.0.0 listed it on the
next call.
