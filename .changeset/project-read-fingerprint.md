---
'@nielspeter/eess-ts': patch
'@nielspeter/eess-binding': patch
---

A project's read is handed out again, to a rule and to `project(tsconfig).getSourceFiles()`, only
while every path it touched is as it was: each file, folder and `package.json` it read, each folder its
include walk listed, and each path module resolution probed and found absent, by its length, times of
modification and of change, inode and device (bugs 0716 and 0717). A file created where an import now
resolves (`lib/e.ts` beside the `lib/e/index.ts` it found), or a same-length edit that puts the time of
modification back, is now seen by the next rule and by `getSourceFiles()`, as a fresh process sees it;
1.0.1 kept the old read. `getSourceFiles()` of a project that has not changed answers from the list it
kept, with no read: about 2 ms a call on this repository's `packages/ts`, where 1.0.1 read the whole
project each time, about 150 ms (bug 0705). A path changed less than two seconds before it was read is
not trusted, so a project read just after a build is read again until then.
