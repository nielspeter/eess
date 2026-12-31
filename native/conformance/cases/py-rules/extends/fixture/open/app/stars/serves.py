"""A module that serves any name, beside such an import."""

from absent.orm import *


def __getattr__(name):
    return make(name)
