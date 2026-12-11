---
'@nielspeter/eess': major
'@nielspeter/eess-ts': major
'@nielspeter/eess-mermaid': major
---

`check --watch` re-runs when a folder is moved or renamed into, out of or within a watched directory, and after a watched file (a rule file) is saved by renaming a new file over it, as many editors save (bug 0676). A moved folder was reported by its own name, which no file pattern matches, and on Linux the events of the files a moved-in folder brings were dropped; a watched file was watched by its inode, so after such a save no later edit was seen until the watch was restarted.
