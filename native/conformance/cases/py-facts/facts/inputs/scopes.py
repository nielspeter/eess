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
