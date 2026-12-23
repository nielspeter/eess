from .util import x


def name_of(function):
    return function.__globals__.get('__name__'), function.__globals__['__package__']
