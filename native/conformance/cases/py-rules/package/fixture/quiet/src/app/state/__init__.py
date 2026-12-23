from .core import CORE


class State:
    def __init__(self, **given):
        for name, value in given.items():
            setattr(self, name, value)
