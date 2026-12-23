from functools import cached_property


class Base:
    def close(self): ...


class Store(Base):
    def __init__(self):
        self.open = True

    def commit(self): ...

    @cached_property
    def size(self):
        return 0

    @classmethod
    def connect(cls):
        return cls()


store = Store()
