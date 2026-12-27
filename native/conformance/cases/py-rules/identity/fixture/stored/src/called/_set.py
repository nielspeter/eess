import types
called = types.SimpleNamespace()
called.util = 1
me = called
me.util = 1
for name in ['util']:
    setattr(called, name, 1)
