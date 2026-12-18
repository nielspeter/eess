FLAG = False
if FLAG:
    try:
        from os import getenv as o
    except Exception: pass
else:
    try:
        from . import b
    except Exception: pass
try:
    b("A")
except Exception: pass
