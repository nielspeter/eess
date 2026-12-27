class Own(Exception):
    pass


def __getattr__(name):
    return Own
