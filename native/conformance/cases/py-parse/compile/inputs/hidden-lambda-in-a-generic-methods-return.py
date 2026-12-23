class C:
    def f[T](self) -> Annotated[T, Field(default_factory=lambda: 1)]: pass
