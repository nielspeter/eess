FLAG = False
if not FLAG:
    try:
        from os import getenv as a
    except Exception: pass
else:
    try:
        from cycp.b import *
    except Exception: pass
try:
    b = a.b
except Exception: pass
try:
    b.a.b("A")
except Exception: pass
