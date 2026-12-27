from pkgutil import extend_path

__path__ = extend_path(__path__, __name__)

try:
    from may_fast import plugin
except ImportError:
    pass
