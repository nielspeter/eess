---
'@nielspeter/eess-md': patch
'@nielspeter/eess-binding': patch
---

`resolveLink` on a link whose fragment reaches a Markdown file outside the corpus no longer reads and
parses that file at every call (up to 5 ms a call on 1.0.1, bug 0712): the engine keeps its reading
while the file stays as it was (its length, times of modification and of change, inode and device),
and reads it again when it changes, even when an edit puts its time of modification back. The answer still follows the file, as in 1.0.0 and 1.0.1.
