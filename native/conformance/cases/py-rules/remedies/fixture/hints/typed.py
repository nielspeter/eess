from dataclasses import dataclass


class Settings:
    debug = False


first, second = 1, "b"


@dataclass
class Job:
    LIMIT = 5
    name: str


Json = dict[str, int]
Failed = ValueError
size: int = 1


class Worse(Failed):
    pass


def fails() -> bool:
    try:
        raise Failed("no")
    except Failed as error:
        return isinstance(error, Failed) and isinstance(Failed(), ValueError)


def load(path, times: int = 1):
    print(path, times)


def counted(name: str) -> int:
    return len(name)
