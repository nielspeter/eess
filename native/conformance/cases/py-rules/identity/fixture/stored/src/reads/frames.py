from .util import x


def caller(frame):
    return frame.f_globals['__name__'], frame.f_locals
