from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

plugin = 1
for _ in range(1):
    del plugin
