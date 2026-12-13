class Box[T](Base[T]):
    def get[U](self, other: U) -> T:
        local: T = other
        return local


def pair[K, V](key: K, value: V) -> tuple[K, V]:
    return key, value


type Alias[X] = list[X]


def lambdas(scale):
    by = lambda v, w=scale: v * w + scale
    return by
