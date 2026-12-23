---
'@nielspeter/eess-binding': none
'eess-py': none
---

eess-py says of a rule that names what an object has (`not_call("subprocess.Popen.wait")`) that it passes over every object, where it was
green and silent, and of a rule that names what a class does not have (`subprocess.Popen.runn`) that it names nothing (bug 0898). Only
eess-py's own crate and its description of the steps change; nothing eess's Node packages ask of the library does, and nothing is published.
