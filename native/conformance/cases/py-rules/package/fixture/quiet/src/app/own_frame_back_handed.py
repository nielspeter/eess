import sys, helpers
def g(): helpers.on_frame(sys._getframe().f_back, "__pack" + "age__", "other")
g()
from .util import WHO
