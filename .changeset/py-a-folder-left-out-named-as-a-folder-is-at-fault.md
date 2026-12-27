---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: a rule of absence whose glob names a folder its walk leaves out as a folder (`reside_in("node_modules")`,
`"env/lib"`) or with `\` between its folders (`env\lib\**`) is red where that folder holds Python, as it is for a
folder the walk keeps: the glob is at fault, and no name of what is not there. Nothing eess's Node packages ask of the
library changes, and nothing is published.
