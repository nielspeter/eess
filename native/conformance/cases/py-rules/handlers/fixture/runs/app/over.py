ODD = (KeyError,)
OWN = (KeyError,)

from app.first import *
from app.lazy import LAZY


def one_that_a_star_takes_over(go, flag):
    try:
        go()
    except ODD:
        pass


def one_that_no_star_has(go, flag):
    try:
        go()
    except OWN:
        pass


def one_that_a_module_makes(go, flag):
    try:
        go()
    except LAZY:
        pass
