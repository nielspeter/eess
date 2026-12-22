---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py reads a source's bytes as each Python reads them (plan 0686, tasks 6 and 8): UTF-8, with a byte-order mark or a
cookie that agrees, and ASCII under an ASCII cookie; a file in any other codec is a cause that names the codec and
says to convert it or leave it out, where an ASCII or Latin-1 cookie was read over before. A `\N{…}` that the version's own Unicode does
not name, and every other escape a string may not hold, is the syntax error that Python reports, in its words. Nothing is
published from this branch.
