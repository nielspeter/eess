def f(): pass


f.__globals__['__package__'] = 'elsewhere'
from .util import x
