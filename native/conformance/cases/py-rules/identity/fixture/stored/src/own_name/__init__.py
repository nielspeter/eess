def _f(): pass
for name in ['more']:
    _f.__globals__[name] = 1
