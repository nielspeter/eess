from bad import *
import json as j
from fine import os as held


def go(x: object) -> None: ...


class K:
    def go(self) -> None: ...


kept = j.loads


def inner() -> None:
    local = j.dumps
    local("X")


j.loads("1")
held.getcwd()
go("X")
K.go(K)
kept("X")
