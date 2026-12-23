import types
import called_or_held


class Held:
    it = types.SimpleNamespace()


if not __name__:
    me = called_or_held
else:
    me = Held.it
me.util = 1
