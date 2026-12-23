import sys, inspect
def where():
    f = sys._getframe(1)
    while f and f.f_globals.get("__name__") == __name__: f = f.f_back
    return inspect.currentframe().f_code.co_name
where()
from .util import WHO
