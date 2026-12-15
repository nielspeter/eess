def bare(a, b):
    return a


def hinted(a: int, /, b: str, *args: int, c: bool = False, **kwargs: str) -> None: ...


def partly(a: int, b) -> None: ...


def no_return(a: int): ...


def stars(*args, **kwargs) -> None: ...


def none() -> None: ...


async def waits(a): ...


def outer() -> None:
    def inner(x): ...

    class Local:
        def method(self, y): ...


untyped = lambda a: a
