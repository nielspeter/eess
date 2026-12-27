from shadowing import *
from builtins import *


def either(go):
    try:
        go()
    except Exception:
        pass
