def import_module(name: str) -> object:
    parent = __import__(name)
    where = parent.__path__
    return where
