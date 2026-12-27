from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

plugin = 1
try:
    raise ValueError
except ValueError as plugin:
    pass
