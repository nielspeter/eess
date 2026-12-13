# A comprehension in a scope that sees a class's names is not inlined: a scope of its own
# (spike 0693). CPython 3.12 refuses it when it compiles the module.
class Holder:
    type Pairs = list[[k for k in range(2)]]

    def m[T: [v for v in range(2)]](self, x: T) -> None:
        return None
