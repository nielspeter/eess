from errors import Failed, more

ERRORS = (ValueError, KeyError)
SAME = ERRORS
NONE = ()
NOTHING = None
ADDED = NONE
ADDED += more()
MADE = more()
GROWN = NONE
GROWN += (OSError,)
for EACH in ERRORS:
    pass
(WALRUS := (ValueError,))
A, B = (ValueError, OSError), KeyError
Failed = (Failed, OSError)


class Own(Exception):
    errors = (OSError,)

    def read(self, given, *rest, only=(), **more):
        local = (OSError,)
        named = OSError
        try:
            pass
        except (ERRORS, SAME, NONE, NOTHING, ADDED, MADE, GROWN, EACH, WALRUS, A, B, Own, Failed):
            pass
        except (given, rest, only, more, local, named, self.errors):
            pass

        def closes():
            nonlocal named
            named = (OSError,)
            return given, local

    try:
        pass
    except errors:
        pass


def sets():
    global LATE
    LATE = (OSError,)


def reads(kind=(OSError,)):
    try:
        pass
    except LATE:
        pass
    return lambda given: (given, kind, [given for given in kind])


import errors

STARRED = (*ERRORS, OSError, *(KeyError, errors.Lost))
SUMMED = ERRORS + (OSError,) + errors.MORE
BOTH = ERRORS + SAME
NUMBER = 1 + 2
TEXT = "a" + name
PARTLY = (OSError, *more(), "text", (KeyError,), errors.Lost)
TWICE = (OSError,)
TWICE = (KeyError,)
TWICE += ERRORS
TWICE += (errors.Lost,)
TWICE -= ERRORS
(HELD := (OSError,))
LEFT, RIGHT = (OSError,), ERRORS
if NUMBER:
    EITHER = OSError
else:
    EITHER = (OSError,)


def adds():
    global TWICE
    TWICE += (BufferError,)
    here = ()
    here += (OSError,)
    try:
        pass
    except (STARRED, SUMMED, BOTH, NUMBER, TEXT, PARTLY, TWICE, HELD, LEFT, RIGHT, EITHER, here):
        pass
    except ERRORS + (OSError,):
        pass
    except (*ERRORS, *more()):
        pass
    except ERRORS + more():
        pass
    except ():
        pass
