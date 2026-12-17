import contextlib

from app import errors
from app.errors import MIXED, NARROW, TAKEN

HERE = (ValueError, Exception)
NONE = ()
GROWN = (ValueError,)
GROWN += (Exception,)


def a_class_of_that_name(go, flag):
    class kinds(ValueError):
        pass

    try:
        go()
    except kinds:
        pass


def a_tuple(go, flag):
    try:
        go()
    except HERE:
        pass


def a_grown_one(go, flag):
    try:
        go()
    except GROWN:
        pass


def an_imported_tuple(go, flag):
    try:
        go()
    except MIXED:
        pass


def a_narrow_one(go, flag):
    try:
        go()
    except NARROW:
        pass


def one_given_another(go, flag):
    try:
        go()
    except TAKEN:
        pass


def of_a_module(go, flag):
    try:
        go()
    except errors.MIXED:
        pass


def nothing(go, flag):
    try:
        go()
    except NONE:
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


def a_sum(go, flag):
    try:
        go()
    except NARROW + (Exception,):
        pass


def one_of_two(go, flag):
    try:
        go()
    except Exception if flag else ValueError:
        pass


def told_of(go, flag):
    try:
        go()
    except MIXED as error:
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
