def _f(): pass
for name in ['util']:
    _f.__globals__[name] = 1
