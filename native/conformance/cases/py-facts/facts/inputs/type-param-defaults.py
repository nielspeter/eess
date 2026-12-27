def first[T = int](items: list[T]) -> T: ...


class Box[*Ts = *tuple[int, str]]: ...


type Handler[**P = [int, str]] = Callable[P, None]


def h[A, B = A]():
    pass
