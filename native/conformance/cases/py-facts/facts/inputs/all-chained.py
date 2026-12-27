__all__ = a = ["x"]
b = __all__ = ["y"]
__all__[0] = "z"
__all__[1:] = ["w"]
del __all__[0]
__all__ *= 2
__all__.insert(0, "v")
__all__.sort()
__all__.count("x")
from .core import __all__
from .other import names as __all__
__all__[0]: str = "u"
