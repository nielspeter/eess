import sys
setattr(sys.modules.get(__name__), "__pack" + "age__", "other")
from .util import WHO
