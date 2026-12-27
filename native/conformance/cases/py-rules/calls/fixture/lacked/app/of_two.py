try:
    from ._speed import mark
except ImportError:
    from ._slow import mark

mark("A")
