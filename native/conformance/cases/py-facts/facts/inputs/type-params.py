type Alias[T] = list[T]


def first[T: (int, str), *Ts, **P](items: list[T], *args: *Ts) -> T:
    return items[0]


class Box[T](Generic[T], metaclass=Meta):
    def get[U](self, other: U) -> tuple[T, U]: ...


type Pair[K, V: (int, str)] = tuple[K, V]
type Callback[**Args, *Rest] = Callable[Args, tuple[*Rest]]


def wrap[**P, R](fn: Callable[P, R]) -> Callable[P, R]:
    type Local = list[R]
    return fn


class Registry[T: Hashable, *Ts]:
    type Entry = dict[str, T]
