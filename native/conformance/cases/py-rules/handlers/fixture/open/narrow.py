from json import JSONDecodeError
from tkinter import *

from lazy import Given
from made import *
from made import Error


class Own(Exception):
    pass


def builtins(go):
    try:
        go()
    except (ValueError, KeyError):
        pass


def its_own(go):
    try:
        go()
    except Own:
        pass


def of_the_library(go):
    try:
        go()
    except JSONDecodeError:
        pass


def of_a_compiled_module(go):
    try:
        go()
    except Error:
        pass


def handed_on(go):
    try:
        go()
    except Given:
        pass
