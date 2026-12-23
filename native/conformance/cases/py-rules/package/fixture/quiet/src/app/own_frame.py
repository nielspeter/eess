import sys
sys._getframe().f_globals["__pack" + "age__"] = "other"
from .util import WHO
