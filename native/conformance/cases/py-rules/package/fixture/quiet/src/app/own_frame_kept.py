import sys
f = sys._getframe()
g = f.f_globals
g["__pack" + "age__"] = "other"
from .util import WHO
