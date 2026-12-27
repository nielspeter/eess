import typing

LIMIT: int = 3
PENDING: typing.Any


def outer(x: Outer = default) -> Result:
    local: Local = x
    bare: Bare

    def inner(y: Inner) -> x:
        return y

    return inner


class Model:
    field: Field = make()
    other: OtherField

    def method(self, value: Value) -> Model:
        return value
