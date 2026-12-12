__all__ = ["a", 'b' 'c']
__all__: list[str] = ("d",)
__all__ += extra
__all__ += [f"e"]
__all__ = [b"f"]
__all__.append(name)
__all__.extend(("g", "h"))
__all__.append("i", "j")
__all__.extend(["k"], more=1)
__all__.remove("a")
if condition:
    __all__.append("l")
try:
    __all__ += ["m"]
except NameError:
    pass
__all__ = __all__ + ["n"]
a = __all__ = ["o"]


class C:
    __all__ = ["not-module-level"]


def f():
    __all__ = ["nor-this"]
