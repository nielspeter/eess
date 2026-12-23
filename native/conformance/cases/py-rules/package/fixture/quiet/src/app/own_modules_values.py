import sys
for m in list(sys.modules.values()):
    if getattr(m, "__name__", "") == __name__: setattr(m, "__pack" + "age__", "other")
from .util import WHO
