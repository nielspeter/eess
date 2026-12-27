# A name of the project's own that is spelled `staticmethod` makes no static method.
def staticmethod(f: object) -> object:
    return f


class Mine:
    @staticmethod
    def method(self) -> None: ...
