---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py: a name that the project's code sets on a package from outside it (`pkg.util = None`, `setattr`, its `__dict__`), given what is written out there, or a package sets on itself by a function's `__globals__`, is what `from pkg import util` may take, in place of the package's module `util`. It was read as the module, so a rule that allowed only that passed. The finding names the file and the line that set it (bug 0850). A name given what a call or another name gives is still read as the module (bug 0853).
