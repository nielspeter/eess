class A(metaclass=Meta, *bases):
    pass


class B(Base, **options, flag=True):
    pass
