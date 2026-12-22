def f(): pass


for name in ['__package__']:
    f.__globals__[name] = 'elsewhere'
from .util import x
