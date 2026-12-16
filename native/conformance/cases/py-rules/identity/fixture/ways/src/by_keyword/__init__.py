import pkgutil

NAMES = [each.name for each in pkgutil.iter_modules(path=__path__)]
