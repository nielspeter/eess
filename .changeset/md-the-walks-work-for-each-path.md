---
'@nielspeter/eess-binding': patch
---

A corpus beside many files loads in about a third of the processor time (bug 1107). The walk resolved its root again for
every file it listed, each root of the corpus was tried against every path, and the corpus's key was made of a copy of
the whole list. Measured on a tree with a million files beside 91 documents, in Node: about 6.9 s of processor time before,
about 2.5 s after. Every dialect that lists a folder through the kernel's walk (eess-md, eess-py, eess-crossvalidate) gets the
first part. No answer changes: the same paths in the same order, the same key, the same refusals. The memory a large
list takes is unchanged, and a folder is still entered unless its name is one of the seven.
