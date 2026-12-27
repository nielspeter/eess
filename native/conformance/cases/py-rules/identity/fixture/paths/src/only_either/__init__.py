from pkgutil import iter_modules

NAMES = [each.name for each in iter_modules(__path__)]
import sys

if sys.platform == "win32":
    loads = 1
else:
    loads = 2
