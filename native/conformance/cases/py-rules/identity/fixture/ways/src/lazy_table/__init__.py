TABLE = {"late": "json"}


def __getattr__(name: str) -> object:
    if name not in TABLE:
        raise AttributeError(name)
    names = globals()
    for each in TABLE:
        names[each] = 1
    return names[name]
