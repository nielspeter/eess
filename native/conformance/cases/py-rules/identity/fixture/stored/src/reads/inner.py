from .util import x
from .others import wraps


def named(): pass


def late():
    @wraps
    def named(): pass

    named.__globals__['__package__'] = 'elsewhere'


late()
