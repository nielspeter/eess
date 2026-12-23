from .b import B

A = 1


def fill(it, **given):
    for name, value in given.items():
        setattr(it, name, value)
