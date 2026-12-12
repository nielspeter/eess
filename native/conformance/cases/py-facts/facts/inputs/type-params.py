type Alias[T] = list[T]


def first[T: (int, str), *Ts, **P](items: list[T], *args: *Ts) -> T:
    return items[0]


class Box[T](Generic[T], metaclass=Meta):
    def get[U](self, other: U) -> tuple[T, U]: ...
