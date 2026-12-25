def __getattr__(name):
    if name != 'late':
        raise AttributeError(name)
    globals()[name] = 1
    return 1
