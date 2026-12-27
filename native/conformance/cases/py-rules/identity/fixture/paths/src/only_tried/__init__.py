from pkgutil import iter_modules

NAMES = [each.name for each in iter_modules(__path__)]
try:
    from json import loads
except ImportError:
    loads = None
