class R: ...
r = R()
vars(r).update(a=1)
def f(o, **k): vars(o).update(k)
f(r, b=2)
from .util import WHO
