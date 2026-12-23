try:
    from ._speed import mark
except ImportError:
    mark = None

mark("A")
