import builtins
from builtins import Exception as Renamed

import app
from app import errors
from app.errors import *
from .errors import *
from app.either import Any
from app.errors import Anything, Base

Assigned = Exception


def bare(go, flag):
    try:
        go()
    except:
        pass


def named(go, flag):
    try:
        go()
    except Exception:
        pass


def base(go, flag):
    try:
        go()
    except BaseException:
        pass


def in_a_tuple(go, flag):
    try:
        go()
    except (ValueError, Exception):
        pass


def of_builtins(go, flag):
    try:
        go()
    except builtins.Exception:
        pass


def renamed(go, flag):
    try:
        go()
    except Renamed:
        pass


def assigned(go, flag):
    try:
        go()
    except Assigned:
        pass


def assigned_here(go, flag):
    here = Exception
    try:
        go()
    except here:
        pass


def from_another_module(go, flag):
    try:
        go()
    except Anything:
        pass


def its_base(go, flag):
    try:
        go()
    except Base:
        pass


def by_a_star(go, flag):
    try:
        go()
    except Plain:
        pass


def twice_handed_on(go, flag):
    try:
        go()
    except app.Whatever:
        pass


def of_a_module(go, flag):
    try:
        go()
    except errors.Anything as error:
        pass


def after_a_narrow_one(go, flag):
    try:
        go()
    except ValueError:
        pass
    except Exception:
        pass


def of_a_group(go, flag):
    try:
        go()
    except* Exception:
        pass


def among_an_expression(go, flag):
    try:
        go()
    except (*errors.NARROW, Exception):
        pass


def in_a_closure(go, flag):
    caught = Exception

    def inner():
        try:
            go()
        except caught:
            pass

    inner()


class Reader:
    Own = Exception

    def method(self, go, flag):
        try:
            go()
        except Exception:
            pass

    try:
        size = undefined
    except Exception:
        size = 0


def method(go, flag):
    Reader().method(go, flag)


def choose() -> None:
    global Chosen
    Chosen = Exception


choose()


def set_by_a_function(go, flag):
    try:
        go()
    except Chosen:
        pass


def beside_one_not_known(go, flag, kinds=ValueError):
    try:
        go()
    except (kinds, Exception):
        pass


def beside_one_of_two(go, flag):
    try:
        go()
    except (Any, Exception):
        pass
