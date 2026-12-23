def f(): pass


f.__globals__['y'] = 1
from .util import x
