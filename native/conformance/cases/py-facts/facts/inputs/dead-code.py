# Code the compiler removes: no instruction to read a lookup from (spike 0693).
import os


def after_return():
    return 1
    os.getenv("A")


def after_raise():
    raise ValueError
    os.getenv("B")


def after_continue(xs):
    for x in xs:
        continue
        os.getenv(x)


if False:
    os.getenv("C")

while 0:
    os.getenv("D")

if not __debug__:
    os.getenv("E")

dead_arm = 1 if True else os.getenv("F")
other_arm = os.environ if 0 else None


def fused(a, os):
    s = a + os
    t = 1 if True else os.getenv("X")
    return s, t


def annotated(a, b):
    c: b = a + b
    return c


evaluated: [j for j in range(2)] = []
folded = [
    0
    for a in range(10)
    if a or [1] or True
]

if __debug__:
    debugging = os.getenv("DEBUG")
