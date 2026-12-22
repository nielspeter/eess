from .util import x
from .others import given, wraps


@wraps
def f(): pass


f.__globals__['__package__'] = 'elsewhere'
given.__globals__.update(threading=1, __package__='elsewhere')
from .util import x as y
