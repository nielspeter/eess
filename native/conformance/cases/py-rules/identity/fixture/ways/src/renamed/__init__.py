from pkgutil import iter_modules as modules

NAMES = [each.name for each in modules(__path__)]
