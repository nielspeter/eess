__all__ = ["getenv", "run"]


def __getattr__(name: str) -> object:
    import os
    return print if name == "run" else getattr(os, name)
