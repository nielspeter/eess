import sys
all_of = sys.modules
setattr(all_of[__name__], "__pack" + "age__", "other")
from .util import WHO
