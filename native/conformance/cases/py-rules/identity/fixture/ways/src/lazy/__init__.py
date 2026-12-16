def __getattr__(name: str) -> object:
    if name != "late":
        raise AttributeError(name)
    globals()[name] = __spec__.parent
    return __spec__.parent
