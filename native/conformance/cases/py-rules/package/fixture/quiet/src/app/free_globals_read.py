import sys

A = 1
print(globals()["A"], "A" in globals(), globals().get("A"), "{A}".format(**globals()), file=sys.stderr)
globals()["B"] = 2

from .util import WHO
