"""The orders' database."""

_LIMIT = int("3")


class _Pool:
    def get(self) -> int:
        return _LIMIT


def connect(name: str) -> str:
    return name


def save(order: object) -> None: ...
