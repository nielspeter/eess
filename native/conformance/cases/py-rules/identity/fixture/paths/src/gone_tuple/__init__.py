from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

x = plugin = 1
del (x, plugin)
