__path__.append('nowhere')
from . import util
if not util:
    util = 1
