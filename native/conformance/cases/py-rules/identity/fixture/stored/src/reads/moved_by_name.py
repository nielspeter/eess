def f(): pass


for name in ['more']:
    f.__globals__[name] = 1
from .util import x
