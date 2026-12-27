import contextlib

from app import errors
from app.errors import MIXED

PARTLY = (ValueError, *errors.more())
GROWN = (ValueError,)
GROWN += errors.more()
if errors.HELD:
    EITHER = (ValueError, Exception)
else:
    EITHER = (ValueError,)


def a_class_of_that_name(go, flag):
    class kinds(ValueError):
        pass

    try:
        go()
    except kinds:
        pass


def a_parameter(go, flag, kinds=Exception):
    try:
        go()
    except kinds:
        pass


def a_call(go, flag):
    try:
        go()
    except tuple(errors.MIXED):
        pass


def one_of_two(go, flag):
    try:
        go()
    except Exception if flag else ValueError:
        pass


def told_of(go, flag, kinds=Exception):
    try:
        go()
    except kinds as error:
        print(error)


class Held:
    kinds = (ValueError, Exception)

    def method(self, go, flag):
        try:
            go()
        except self.kinds:
            pass


def method(go, flag):
    Held().method(go, flag)


def suppressed(go, flag):
    with contextlib.suppress(Exception):
        go()


def of_an_object(go, flag):
    try:
        go()
    except errors.HELD.kinds:
        pass


def one_given_here(go, flag, kinds=Exception):
    mine = kinds
    try:
        go()
    except mine:
        pass


def partly_read(go, flag):
    try:
        go()
    except PARTLY:
        pass


def grown_by_a_call(go, flag):
    try:
        go()
    except GROWN:
        pass


def one_of_two_tuples(go, flag):
    try:
        go()
    except EITHER:
        pass
