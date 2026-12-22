class Held:
    def __init__(self, **values):
        self.__dict__.update(values)
        self.__dict__['__package__'] = 'elsewhere'
        self.__package__ = 'elsewhere'


Held(more=1)
from .util import x
