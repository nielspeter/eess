import types
import called_by_another
held = types.SimpleNamespace(it=types.SimpleNamespace())
called_by_another = held.it
called_by_another.util = 1
