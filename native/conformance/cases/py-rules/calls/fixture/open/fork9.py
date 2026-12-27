class Held:
    def __getattr__(self, name: str) -> "Held":
        return self


x = Held()
