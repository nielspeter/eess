from .util import x
from .others import given, wraps


@wraps
def decorated(): pass


def twice(): pass


@wraps
def twice(): pass


def assigned(): pass


def made(): pass


def handed(): pass


def imported(): pass


def change(handed): handed.__globals__['__package__'] = 'elsewhere'


from .others import given as imported
assigned = given
made = wraps(made)
change(given)
handed.__dict__['__package__'] = 'elsewhere'
handed.__globals__.update(threading=1)
for function in [decorated, twice, assigned, made, imported]:
    assert function is given
decorated.__globals__['__package__'] = 'elsewhere'
twice.__globals__['__package__'] = 'elsewhere'
assigned.__globals__['__package__'] = 'elsewhere'
made.__globals__['__package__'] = 'elsewhere'
imported.__globals__['__package__'] = 'elsewhere'
given.__globals__.update(__package__='elsewhere')
from .util import x as y
