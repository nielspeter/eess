import errno

from app import errors
from app.errors import MIXED, NARROW, SUMMED, TAKEN, Anything

HERE = (ValueError, Exception)
NONE = ()
GROWN = (ValueError,)
GROWN += (Exception,)
ADDED = (ValueError,) + (Exception,)
AGAIN = ADDED
NUMBERS = errno.ENOENT + errno.EPERM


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


def a_sum(go, flag):
    try:
        go()
    except NARROW + (Exception,):
        pass


def of_a_sum(go, flag):
    try:
        go()
    except SUMMED:
        pass


def of_stars(go, flag):
    try:
        go()
    except errors.STARRED:
        pass


def among_others(go, flag):
    try:
        go()
    except (OSError, *MIXED):
        pass


def beside_one_not_known(go, flag, kinds=ValueError):
    try:
        go()
    except (kinds, Exception):
        pass


def assigned_here(go, flag):
    mine = (KeyError, Anything)
    try:
        go()
    except mine:
        pass


def added_to_here(go, flag):
    mine = ()
    mine += NARROW
    mine += (OSError,)
    try:
        go()
    except mine:
        pass


def given_itself(go, flag):
    mine = (KeyError,)
    for _ in (1, 2):
        mine = mine + (OSError,)
    try:
        go()
    except mine:
        pass


def another_of_a_sum(go, flag):
    try:
        go()
    except AGAIN:
        pass
