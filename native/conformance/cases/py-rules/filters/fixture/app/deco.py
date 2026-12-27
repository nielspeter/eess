import builtins


def login(f): ...


@login
def home(a): ...


class C:
    @builtins.property
    def p(self, a): ...
