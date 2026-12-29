---
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-mermaid': patch
---

**`check --watch` sees an edit saved while its first run goes on** (bug 1177). The watch began when the first run had ended, so its `✓` stood over a file that breaks a rule until the next save. It begins before that run now, and such an edit is run for as soon as the run ends, as in every later run.

**A check that was green can turn red** by it, while you watch: an error in the first run that is no finding, such as a `--baseline` file that is not JSON, is printed. Before, the watch said `Watching for changes...` and nothing else.

**A rule file that writes a watched file on every run now runs without end from the start.** It did before from your first edit on; the watch sees what the first run writes too now. Write the file only when its text differs, or outside `watchDirs`.
