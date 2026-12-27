import functools
import functools as ft
from functools import cache
from functools import cache as memo

from app.deco import login


def plain(a): ...


def _private(a): ...


async def waits(a): ...


@cache
def cached(a): ...


@memo
def renamed(a): ...


@functools.cache
def qualified(a): ...


@ft.lru_cache(maxsize=1)
def called(a): ...


@login
@cache
def both(a): ...


@login
def logged_in(a): ...


class Model:
    @property
    def name(self, a): ...

    @name.setter
    def name(self, value): ...

    @staticmethod
    def parse(a): ...

    async def _load(self, a): ...

    class _Meta:
        def of(self, a): ...


def outer(a):
    def inner(a): ...
