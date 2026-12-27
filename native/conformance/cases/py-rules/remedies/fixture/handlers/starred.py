from shared import *
from gone import *


def swallows(go):
    try:
        go()
    except Exception:
        return None
