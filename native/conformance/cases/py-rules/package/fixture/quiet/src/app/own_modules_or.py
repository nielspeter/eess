import sys
me = (sys.modules.get(__name__) or None)
vars(me)["__pack" + "age__"] = "other"
from .util import WHO
