import helpers, other
names = [k for k in vars(other) if k.startswith("__pa") and k != "__path__"]
def fill(o):
    for k in names: setattr(o, k, getattr(other, k))
fill(helpers.caller())
from .util import WHO
