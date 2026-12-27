# How CPython's compiled code looks up each name, and what binding that reads (spike 0693).
import json
import os
from typing import Any
from .utils import helper

helper()


class Scaled:
    factor = 2
    items = [1, 2]
    scaled = [i * factor for i in items]


class Dumps:
    json = None
    out = [json.dumps(i) for i in range(3)]


def setup():
    global np
    import numpy as np


def use_np():
    return np.array([1])


def setup_env():
    global env
    from os import environ as env


def use_env():
    return env.get("C")


def first[T](x: T) -> T:
    return T


class Box[T](list[T]):
    def get[U](self, u: U, key: Any) -> T:
        return json.loads(u)


def outer_generic[A](a: A):
    def inner[B](b: B) -> A:
        return b

    return inner


def closure():
    import logging

    def inner():
        return logging.getLogger("x")

    return inner


def class_reads_closure():
    level = 1

    class Inner:
        seen = level
        other = os.sep

    return Inner


def outer_json():
    import json as j

    class C:
        j = None

        def m(self):
            return j.dumps({})

    return C


def cells(xs):
    total = 0

    def add():
        return total

    return [lambda: x for x in xs], add


def walrus_in_generator(xs):
    g = (y := os.sep for x in xs)
    return y, g


class K:
    def m(self):
        return __class__.__name__, super().__init__()


class Static:
    @staticmethod
    def s(os):
        return os.getenv("X")


os.getenv("A")
os = None

try:
    from os import getenv
except ImportError:
    getenv = None
getenv("B")


class ReadsBeforeRebinding:
    x = json.dumps({})
    json = None


def rebinds_after():
    import shutil

    shutil.which("B")
    shutil = None


def maker():
    x = 1

    class Shadow:
        x = 2
        ys = [x for _ in range(2)]

    return Shadow, x


def factory():
    Alias = int

    class Seen:
        Alias = str

        def m[T](self, x: Alias) -> T:
            return x

    return Seen



class Declares:
    global shared

    def m[T](self, x: shared) -> T:
        return x
