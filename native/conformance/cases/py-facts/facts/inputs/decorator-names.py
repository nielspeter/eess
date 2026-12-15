import functools
from functools import cache as memo

registry = {}


def route(path):
    return lambda f: lambda g: f


@functools.lru_cache(maxsize=1)
def called(): ...


@route("/")(1)
def called_twice(): ...


@(
    memo
)
def parenthesized(): ...


@(
    route
)("/")
def parenthesized_factory(): ...


@registry["x"]
@memo
def nameless_first(): ...


@route("/").inner
def of_a_call(): ...


@memo
class Decorated:
    @staticmethod
    @memo
    def method(): ...
