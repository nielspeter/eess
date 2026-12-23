__path__.append('nowhere')
try:
    from . import util
except ImportError:
    util = None
