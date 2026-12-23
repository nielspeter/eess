import sys
sys.modules[__name__].__dict__["__pack" + "age__"] = "other"
from .util import WHO
