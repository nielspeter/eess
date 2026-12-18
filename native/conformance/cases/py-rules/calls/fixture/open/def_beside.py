try:
    from os.path import samefile
except ImportError:

    def samefile(one: str, other: str) -> bool: ...
