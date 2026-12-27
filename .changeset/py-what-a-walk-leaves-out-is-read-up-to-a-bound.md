---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads a folder its walk leaves out (a venv, `node_modules`, a hidden folder) up to a bound. Its
Python files are counted up to 100,000 entries: past that the run's note says "more than 100000
entries, not counted" and `left_out` holds `moreThan` in place of `files`. A glob that matches no file
of the project is looked for in each such folder, as before, and now up to 500,000 entries: past that
the glob is at fault, since what it may match was not read, so a rule of absence is red and never
green because a walk ran out; the finding says that a rule about what code does can select by a glob
that matches files eess-py reads and narrow by a filter that is no path, and that a rule about a path
that must stay gone cannot be written beside such a folder yet. Nothing eess's Node packages ask of the library changes,
and nothing is published.
