def fetch(name: str) -> None: ...


def use() -> None:
    fetch = print
    fetch("A")


fetch("A")
