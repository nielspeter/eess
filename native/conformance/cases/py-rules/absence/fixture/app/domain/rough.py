import functools
import os

LIMIT = 3
total: int = 0


def load(path):
    try:
        return open(path).read()
    except Exception:
        return None


@functools.cache
async def fetch(key):
    return os.system(key)  # type: ignore


class Order:
    state = "new"
