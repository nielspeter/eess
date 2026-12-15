from pkgutil import extend_path

__path__ = [__path__[0] + "/v2"] + extend_path(__path__, __name__)
