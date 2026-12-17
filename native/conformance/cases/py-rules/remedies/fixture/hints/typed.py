from dataclasses import dataclass


class Settings:
    debug = False


first, second = 1, "b"


@dataclass
class Job:
    LIMIT = 5
    name: str


Json = dict[str, int]
size: int = 1


def load(path, times: int = 1):
    print(path, times)


def counted(name: str) -> int:
    return len(name)
