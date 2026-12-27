import os.path
import json as js
from collections import OrderedDict as OD, deque

counter = 0
for index, item in enumerate(os.listdir(".")):
    counter = counter + index
with open("f") as handle, open("g") as (first, second):
    pass
try:
    risky()
except ValueError as error:
    del error
del item


def outer(a, b=counter, *rest, key, **options):
    shared = a

    def middle():
        def inner():
            return shared + key + js.dumps(OD())
        return inner

    class Local:
        shared_copy = shared

        def method(self):
            return shared_copy

    match options:
        case {"k": captured, **others}:
            return captured, others
        case [first, *tail] if first:
            return tail
        case Point(x=px) | Point(y=px):
            return px
    return middle, Local, deque


class Top(Base, metaclass=Meta):
    attribute = counter
    other = attribute + 1

    def method(self, value=attribute):
        return attribute, value, self

    class Nested:
        def deep(self):
            return Top, Nested


from os import *
global MODULE_LEVEL


def counter_factory():
    count = 0

    def increment():
        nonlocal count
        count += 1
        return count

    class Reader:
        seen = count

        def read(self):
            return count

    return increment, Reader
