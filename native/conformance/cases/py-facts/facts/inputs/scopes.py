def outer(a=make()):
    class Inner(Base):
        attr = compute()

        def method(self):
            return [g(x) for x in items if p(x)]

        @staticmethod
        async def other():
            await run()

    return lambda y=default(): call(y)


class Top:
    class Nested:
        def deep(self):
            def inner():
                pass
            return inner()


def generator_lines(df, xs):
    one = df(
        (
            a,
            a,
        )
        for a in xs
    )
    two = df(
        (
            b
            for b in xs
        )
    )
    return one, two


def nested_bare_generators(rows, chain):
    return set(
        chain(
            (r.name for r in row)
            for row in rows
        )
    )


try:
    import fcntl
except ImportError:
    def lock(f):
        return False
else:
    def lock(f):
        return fcntl.flock(f)
finally:
    def unlock(f):
        return True


class Annotated:
    a: list[lambda: 1]
    b: int = (lambda: 2)()
    c: list[lambda: 3] = (lambda: 4)()


try:
    def tried():
        return 1
except ValueError:
    def handled():
        return 2
except TypeError:
    def handled_too():
        return 3
else:
    def otherwise():
        return 4
finally:
    def lastly():
        return 5
    def lastly_too():
        return 6


class MoreAnnotated:
    p: list[lambda: 5]
    q: int = (lambda: 6)()
    r: dict[lambda: 7, lambda: 8] = {}


module_a: list[lambda: 1]


def with_annotated_parameter(x: list[lambda: 2]):
    return x


module_b: list[lambda: 3]
