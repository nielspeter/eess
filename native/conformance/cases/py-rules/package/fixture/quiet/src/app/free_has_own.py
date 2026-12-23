def fill(o, k, v):
    if k in vars(o) or k in o.__dict__: setattr(o, k, v)
class R: a = 1
fill(R, "a", 2)
from .util import WHO
