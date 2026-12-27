@first  # a comment after a decorator

# a comment between decorators
@second.attr(arg=value())
@third[0]
def decorated(
    a,  # type: ignore
    b,
):
    pass


@dataclass(frozen=True)
class Point:  # eess-exclude no-op: kept for the test
    x: int
