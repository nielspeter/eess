from gone import *

try:
    import fast
except Exception:
    fast = None

try:
    import slow
except ValueError:
    slow = None
