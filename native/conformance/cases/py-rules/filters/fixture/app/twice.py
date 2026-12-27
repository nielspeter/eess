try:
    from functools import cache
except ImportError:
    from app.compat import cache

try:
    from app.deco import login
except ImportError:
    from .deco import login


@cache
def one(a): ...


@login
def two(a): ...
