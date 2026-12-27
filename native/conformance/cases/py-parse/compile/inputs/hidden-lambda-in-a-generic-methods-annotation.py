class C:
    def f[T](self, a: Annotated[T, Check(lambda b: b > 0)]) -> T: pass
