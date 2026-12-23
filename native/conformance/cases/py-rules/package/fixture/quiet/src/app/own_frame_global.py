import sys, helpers
def g():
    global f
    f = sys._getframe(1)
g()
helpers.on_frame(f, "__pack" + "age__", "other")
from .util import WHO
