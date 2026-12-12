"""One Python file, parsed by eess-py-native's first test (plan 0686, task 1)."""

from __future__ import annotations

import os


def greet(name: str) -> str:
    return f"hello, {name} from {os.getcwd()}"


class Greeter:
    def __init__(self, name: str) -> None:
        self.name = name

    async def greet(self) -> str:
        return greet(self.name)


if __name__ == "__main__":
    print(greet("world"))
