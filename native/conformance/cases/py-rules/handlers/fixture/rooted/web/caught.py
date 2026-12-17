from errors import EACH


def swallows(go):
    try:
        go()
    except EACH:
        pass
