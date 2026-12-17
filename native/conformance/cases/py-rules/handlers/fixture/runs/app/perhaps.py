try:
    from app.first import ODD
except ImportError:
    from app.second import ODD

try:
    from app.first import SHARED as PART
except ImportError:
    PART = (ValueError,)

try:
    from app.second import MORE
except ImportError:
    MORE = (KeyError,)

from app.second import GROWN

if ODD:
    NAMED = (ValueError, Exception)
else:
    NAMED = KeyError


def either_of_two_modules(go, flag):
    try:
        go()
    except ODD:
        pass


def a_module_or_a_narrow_one(go, flag):
    try:
        go()
    except PART:
        pass


def a_tuple_or_a_narrow_one(go, flag):
    try:
        go()
    except NAMED:
        pass


def imported_here_or_not(go, flag):
    try:
        from app.first import SHARED as mine
    except ImportError:
        mine = (ValueError,)
    try:
        go()
    except mine:
        pass


def added_to_there_or_narrow_here(go, flag):
    try:
        go()
    except MORE:
        pass


def imported_there_and_added_to(go, flag):
    try:
        go()
    except GROWN:
        pass
