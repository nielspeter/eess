class Held:
    def __init__(self, **values):
        self.__dict__.update(values)
        self.__dict__['__package__'] = 'elsewhere'
        self.__package__ = 'elsewhere'


class Globals:
    __globals__ = {}


Held(more=1)
Globals.__globals__['__package__'] = 'elsewhere'
from .util import x
