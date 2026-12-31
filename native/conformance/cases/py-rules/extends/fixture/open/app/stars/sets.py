"""A module that a function gives a name, beside such an import."""

from absent.orm import *


def start():
    global Session
    Session = make()


class OfSession(Session):
    pass
