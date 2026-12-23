__path__.append('nowhere')
if not __name__:
    from . import util
