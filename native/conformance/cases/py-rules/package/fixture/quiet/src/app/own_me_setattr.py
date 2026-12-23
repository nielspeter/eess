import sys
me = sys.modules[__name__]
setattr(me, "__pack" + "age__", "other")
from .util import WHO
