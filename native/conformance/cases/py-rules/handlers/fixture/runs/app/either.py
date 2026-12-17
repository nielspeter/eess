try:
    from app.first import SHARED
except ImportError:
    from app.second import SHARED

try:
    from app.first import SHARED as KEPT
except ImportError:
    KEPT = (Exception,)

try:
    from builtins import Exception as Any
except ImportError:
    from builtins import BaseException as Any

from app.errors import NARROW as WIDER
from app.second import MORE

WIDER += (Exception,)

if SHARED:
    BUILTIN = (ValueError, Exception)
else:
    BUILTIN = Exception


def each_of_two_modules(go, flag):
    try:
        go()
    except SHARED:
        pass


def a_module_or_this_one(go, flag):
    try:
        go()
    except KEPT:
        pass


def a_tuple_or_the_builtin(go, flag):
    try:
        go()
    except BUILTIN:
        pass


def by_another_name_here(go, flag):
    near = (KeyError, Exception)
    mine = near
    try:
        go()
    except mine:
        pass


def one_builtin_or_another(go, flag):
    try:
        go()
    except Any:
        pass


def an_imported_one_added_to(go, flag):
    try:
        go()
    except WIDER:
        pass


def one_that_another_module_adds_to(go, flag):
    try:
        go()
    except MORE:
        pass
