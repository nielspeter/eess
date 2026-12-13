# A module that rebinds a builtin, reading it first (spike 0693).
import functools

print = functools.partial(print, flush=True)
print("x")
