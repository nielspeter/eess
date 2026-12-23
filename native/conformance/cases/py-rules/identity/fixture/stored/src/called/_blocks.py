import types
import contextlib
with contextlib.nullcontext(types.SimpleNamespace()) as called:
    called.util = 1
for called in [types.SimpleNamespace()]:
    called.util = 1
