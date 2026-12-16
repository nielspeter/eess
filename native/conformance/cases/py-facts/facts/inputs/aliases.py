"""What an assignment gives a name, where that is another name's value, and what a read of it goes by."""
import os
import sys
from pathlib import Path as P

get = os.getenv
get("A")
first = second = os.environ
first["A"], second.get("B")
annotated: object = os.putenv
annotated("A", "b")
only: object
one, (two, [three]) = os.getenv, (P.home, [sys.exit])
one("A"), two(), three()
*rest, last = os.getenv, os.putenv
last("A", "b"), rest
unpaired, other = os.environ
unpaired, other
called = make()
called.x()
item = os.environ["A"]
item.x
literal = [os.getenv]
literal, literal[0]("A")
text = "a"
text.join("b")
made = lambda key: os.getenv(key)
made("A")
chosen = os.getenv if text else None
chosen("A")
if (found := os.getenv):
    found("A")
twice = os.getenv
twice = os.putenv
twice("A")
again = get
again("A")
get2 = get
os = None
os.getenv("A")
(sys).exit
paren = (P).home
paren()
for each in range(1):
    each.x
with open("a") as held, open("b") as (left, right):
    held.read(), left.read()
match called:
    case [captured, *more]:
        captured.x, more.x
    case {"a": 1, **others}:
        others.x
[walrus := os.getenv for _ in range(1)]
walrus("A")
counted = 1
counted += other
counted.x


def outer(given=get):
    global late
    late = os.getenv
    inner = os.getenv
    given("A"), inner("A"), get("A")

    def nested():
        nonlocal inner
        inner = os.putenv
        inner("A", "b")

    class Held:
        read = os.getenv
        value = read("A")
        get = os.putenv
        both = get("A", "b")

        def method(self):
            read("A"), self.read("A")

    (lambda: (mine := os.getenv)("A"))()
    return [kept("A") for kept in [os.getenv]], [(hidden := os.getenv) for _ in "a"], hidden("A")


late("A")


class Fields:
    read = os.getenv
    value = read("A")
    __private = os.getenv
    private = __private("A")
    names = [read for _ in "a"]


def annotated():
    bare: object
    bare = os.getenv
    chained = (inner := os.getenv)
    return bare("A"), chained("A"), inner("A")


annotated()
