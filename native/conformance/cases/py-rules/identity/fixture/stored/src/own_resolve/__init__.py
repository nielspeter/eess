import pkgutil
setattr(pkgutil.resolve_name(__name__), 'util', 1)
