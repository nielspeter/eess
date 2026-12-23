import sys, helpers
f = sys._getframe()
def g(): helpers.on_frame(f, "__pack" + "age__", "other")
g()
from .util import WHO
