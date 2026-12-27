"""Annotations are strings under this import, never evaluated: on 3.12 and 3.13 in no scope's
table (spike 0693)."""

from __future__ import annotations

import typing


def f(x: typing.Any) -> Undefined:
    local: typing.List = []
    return local


class C:
    y: Other = 1


def outer():
    from typing import Any

    def inner():
        x: Any = 1
        return x

    return inner


def outer_future():
    T = int

    def mid():
        class C:
            y: T = 1

        return C

    return mid


def class_local_future():
    class C:
        T = str
        y: T = 1

    T = 1
    return C, T


import os


class Paths:
    x: os.PathLike
