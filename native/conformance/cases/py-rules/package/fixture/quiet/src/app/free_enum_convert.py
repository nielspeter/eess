import enum
class E(enum.IntEnum):
    A = 1
globals_before = 1
enum.IntEnum._convert_("Z", __name__, lambda n: n == "globals_before")
from .util import WHO
