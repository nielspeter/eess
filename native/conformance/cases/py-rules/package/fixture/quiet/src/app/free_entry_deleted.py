import sys
sys.modules.pop("nothing", None)
sys.modules["app.nothing"] = sys
del sys.modules["app.nothing"]
from .util import WHO
