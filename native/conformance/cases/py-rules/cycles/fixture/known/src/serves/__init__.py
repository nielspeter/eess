from serves.user import X

__all__ = ["text"]


def __getattr__(name):
    raise AttributeError(name)
