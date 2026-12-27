from app import errors


class Kinds:
    broad = (ValueError, Exception)
    one = Exception


TAKEN = (*Kinds.broad, KeyError)
SUMMED = Kinds.broad + (KeyError,)
ADDED = (KeyError,)
ADDED += Kinds.broad
HOLDS = (Kinds.one, KeyError)


def by_a_star(go, flag):
    try:
        go()
    except (*Kinds.broad, KeyError):
        pass


def by_a_sum(go, flag):
    try:
        go()
    except Kinds.broad + (KeyError,):
        pass


def of_an_object_by_a_star(go, flag):
    try:
        go()
    except (*errors.HELD.kinds, KeyError):
        pass


def taken(go, flag):
    try:
        go()
    except TAKEN:
        pass


def summed(go, flag):
    try:
        go()
    except SUMMED:
        pass


def added(go, flag):
    try:
        go()
    except ADDED:
        pass


def held_by_one(go, flag):
    try:
        go()
    except HOLDS:
        pass


class Client:
    kinds = (ValueError, Exception)

    def method(self, go, flag):
        try:
            go()
        except (*self.kinds, KeyError):
            pass


def method(go, flag):
    Client().method(go, flag)
