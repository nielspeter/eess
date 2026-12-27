class Exception(BaseException):
    pass


class Local(Exception):
    pass


def its_own(go, flag):
    try:
        go()
    except Exception:
        pass


def its_own_child(go, flag):
    try:
        go()
    except Local:
        pass
