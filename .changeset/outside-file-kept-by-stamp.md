---
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

`resolveLink` on a link whose fragment reaches a Markdown file outside the corpus no longer reads and
parses that file at every call (up to 5 ms a call on 1.0.1, bug 0712): the engine keeps its reading
while the file's length, time of change and inode stay as they were, and reads it again when they
change. The answer still follows the file, as in 1.0.0 and 1.0.1.
