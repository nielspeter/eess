import sys
class R: ...
setattr(R, "name", 1)
vars(R).get("name")
R.__dict__["name"]
sys.modules["app"].name = 1
sys.modules[__name__].name = 1
from .util import WHO
